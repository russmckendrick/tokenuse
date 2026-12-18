//! AppKit owns positioning, the menu-bar arrow and transient dismissal.
//! The hidden Tauri window owns the webview's IPC identity for its lifetime.
use std::cell::OnceCell;

use objc2::{
    define_class, msg_send, rc::Retained, sel, DeclaredClass, MainThreadMarker, MainThreadOnly,
};
use objc2_app_kit::{
    NSApplication, NSEvent, NSEventMask, NSEventModifierFlags, NSEventType, NSMenu, NSPopover,
    NSPopoverBehavior, NSStatusBarButton, NSView, NSViewController,
};
use objc2_foundation::{NSObject, NSPoint, NSRectEdge, NSSize};
use tauri::{
    tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent},
    Runtime, WebviewWindow,
};

use crate::{TRAY_POPOVER_HEIGHT, TRAY_POPOVER_WIDTH};

thread_local! {
    static POPOVER: OnceCell<Retained<NSPopover>> = const { OnceCell::new() };
    // NSControl holds its action target weakly.
    static STATUS: OnceCell<Retained<StatusAction>> = const { OnceCell::new() };
}

struct Actions {
    button: Retained<NSStatusBarButton>,
    menu: Retained<NSMenu>,
    quick_view: Box<dyn Fn()>,
}

fn opens_menu(button: MouseButton, flags: NSEventModifierFlags) -> bool {
    button == MouseButton::Right || flags.contains(NSEventModifierFlags::Control)
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "TokenUseStatusAction"]
    #[ivars = Actions]
    struct StatusAction;

    impl StatusAction {
        #[unsafe(method(statusClick:))]
        fn status_click(&self, _sender: &NSStatusBarButton) {
            let event = NSApplication::sharedApplication(self.mtm()).currentEvent();
            let secondary = event.is_some_and(|e| {
                let button = match e.r#type() {
                    NSEventType::RightMouseDown | NSEventType::RightMouseUp => MouseButton::Right,
                    _ => MouseButton::Left,
                };
                opens_menu(button, e.modifierFlags())
            });
            self.ivars().click(secondary);
        }
    }
);

impl Actions {
    fn click(&self, secondary: bool) {
        if !secondary {
            (self.quick_view)();
            return;
        }
        close();
        let button = &self.button;
        let bottom = if button.isFlipped() {
            button.bounds().size.height
        } else {
            0.0
        };
        button.highlight(true);
        self.menu.popUpMenuPositioningItem_atLocation_inView(
            None,
            NSPoint::new(0.0, bottom),
            Some(button),
        );
        button.highlight(false);
    }
}

pub fn install<R: Runtime>(builder: TrayIconBuilder<R>, app: &tauri::App<R>) -> tauri::Result<()> {
    let handle = app.handle().clone();
    // tray-icon overlays the status button with a mouse target. Depending on
    // hit testing, either that view or the underlying NSButton receives the click.
    let tray = builder
        .on_tray_icon_event(|_, event| {
            if let TrayIconEvent::Click {
                button: button @ (MouseButton::Left | MouseButton::Right),
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                STATUS.with(|cell| {
                    if let Some(target) = cell.get() {
                        target
                            .ivars()
                            .click(opens_menu(button, NSEvent::modifierFlags_class()));
                    }
                });
            }
        })
        .build(app)?;

    tray.with_inner_tray_icon(move |icon| {
        let mtm = MainThreadMarker::new()?;
        let item = icon.ns_status_item()?;
        let button = item.button(mtm)?;
        let menu = item.menu(mtm)?;
        // AppKit gives an attached menu priority over the button action.
        // Retain the live Tauri menu and present it only on secondary clicks.
        icon.set_show_menu_on_right_click(false);
        item.setMenu(None);
        let target = StatusAction::alloc(mtm).set_ivars(Actions {
            button: button.clone(),
            menu,
            quick_view: Box::new(move || {
                if let Err(error) = crate::quick_view(&handle) {
                    eprintln!("Quick View: {error}");
                }
            }),
        });
        // SAFETY: NSObject's initializer and the selector above have the
        // declared signatures. STATUS retains the target for the tray lifetime.
        unsafe {
            let target: Retained<StatusAction> = msg_send![super(target), init];
            button.setTarget(Some(&target));
            button.setAction(Some(sel!(statusClick:)));
            STATUS.with(|cell| cell.set(target).ok())?;
        }
        button.sendActionOn(NSEventMask::LeftMouseUp | NSEventMask::RightMouseUp);
        Some(())
    })?
    .ok_or_else(|| std::io::Error::other("Unable to configure the Token Use status button"))?;
    Ok(())
}

pub fn close() {
    POPOVER.with(|cell| {
        if let Some(popover) = cell.get() {
            popover.close();
        }
    });
}

pub fn toggle<R: Runtime>(window: &WebviewWindow<R>, tray: TrayIcon<R>) -> tauri::Result<()> {
    window.with_webview(move |webview| {
        let mtm = MainThreadMarker::new().expect("Tauri webview callback runs on the main thread");
        POPOVER.with(|cell| {
            cell.get_or_init(|| {
                // SAFETY: Tauri supplies a live WKWebView (an NSView subclass)
                // on the main thread. Retain it before removing its old parent.
                let view = unsafe { Retained::retain(webview.inner().cast::<NSView>()) }
                    .expect("missing Quick View WKWebView");
                view.removeFromSuperview();
                let controller = NSViewController::new(mtm);
                controller.setView(&view);
                let popover = NSPopover::new(mtm);
                popover.setBehavior(NSPopoverBehavior::Transient);
                popover.setContentViewController(Some(&controller));
                popover.setContentSize(NSSize::new(TRAY_POPOVER_WIDTH, TRAY_POPOVER_HEIGHT));
                popover
            });
        });
        // Resolve the current status button on every opening, including
        // after the user moves the menu bar to another display.
        let _ = tray.with_inner_tray_icon(|inner| {
            POPOVER.with(|cell| {
                let Some(popover) = cell.get() else { return };
                if popover.isShown() {
                    popover.close();
                    return;
                }
                let Some(mtm) = MainThreadMarker::new() else {
                    return;
                };
                let Some(button) = inner.ns_status_item().and_then(|item| item.button(mtm)) else {
                    return;
                };
                if button.window().is_none() {
                    return;
                }
                popover.showRelativeToRect_ofView_preferredEdge(
                    button.bounds(),
                    &button,
                    NSRectEdge::MinY,
                );
                if let Some(controller) = popover.contentViewController() {
                    let view = controller.view();
                    if let Some(panel) = view.window() {
                        panel.makeKeyWindow();
                        panel.makeFirstResponder(Some(&view));
                    }
                }
            });
        });
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_secondary_clicks_request_the_status_menu() {
        let plain = NSEventModifierFlags::empty();
        assert!(!opens_menu(MouseButton::Left, plain));
        assert!(opens_menu(MouseButton::Right, plain));
        assert!(opens_menu(MouseButton::Left, NSEventModifierFlags::Control));
        assert!(!opens_menu(MouseButton::Left, NSEventModifierFlags::Shift));
    }
}
