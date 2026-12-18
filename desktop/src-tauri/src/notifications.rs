use tauri::{AppHandle, Runtime};
use tauri_plugin_notification::NotificationExt;
use tokenuse::{app::BackgroundUsageAlert, copy};

#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct Alert {
    title: String,
    body: String,
}

impl Alert {
    fn coaching(summary: &str, id: &str) -> Self {
        let c = copy::copy();
        Self {
            title: c.desktop.alert_title.clone(),
            body: format!("{} {}", summary, c.coach.rules[id].how_to_improve),
        }
    }

    fn usage(alert: BackgroundUsageAlert) -> Self {
        Self {
            title: copy::copy().brand.usage_alert_title.clone(),
            body: background_alert_body(alert),
        }
    }

    pub(crate) fn show<R: Runtime>(
        &self,
        app: &AppHandle<R>,
    ) -> tauri_plugin_notification::Result<()> {
        app.notification()
            .builder()
            .title(&self.title)
            .body(&self.body)
            .show()
    }
}

// Both the preview and native test use fixed aggregates. This path has no
// access to the archive, notification baselines or automatic alert cooldowns.
pub(crate) fn example(coach: bool) -> Alert {
    let c = copy::copy();
    let mut alert = if coach {
        let id = "runaway-agent-loops";
        let summary = copy::template(
            &c.coach.rules[id].when_triggered,
            &[("count", "4".into()), ("stat", "56".into())],
        );
        Alert::coaching(&summary, id)
    } else {
        Alert::usage(BackgroundUsageAlert {
            calls: 25,
            tokens: 120_000,
            cost_usd: 1.25,
        })
    };
    alert.title = copy::template(&c.desktop.test_title, &[("title", alert.title)]);
    alert
}

pub(crate) fn send_coach_alert<R: Runtime>(
    app_handle: &AppHandle<R>,
    signal: tokenuse::coach::recent::Signal,
) {
    let _ = Alert::coaching(&signal.summary, signal.id).show(app_handle);
}

pub(crate) fn send_background_alert<R: Runtime>(
    app_handle: &AppHandle<R>,
    alert: BackgroundUsageAlert,
) {
    let _ = Alert::usage(alert).show(app_handle);
}

fn background_alert_body(alert: BackgroundUsageAlert) -> String {
    let mut parts = Vec::new();
    if alert.cost_usd > 0.0 {
        parts.push(tokenuse::currency::CurrencyFormatter::usd().format_money(alert.cost_usd));
    }
    if alert.tokens > 0 {
        parts.push(format!("{} tokens", format_compact_count(alert.tokens)));
    }
    if alert.calls > 0 {
        parts.push(format!(
            "{} {}",
            format_int(alert.calls),
            plural(alert.calls, "call", "calls")
        ));
    }

    let summary = if parts.is_empty() {
        copy::copy().status.background_usage_changed.clone()
    } else {
        parts.join(", ")
    };
    copy::template(
        &copy::copy().status.background_usage_body,
        &[("summary", summary)],
    )
}

fn format_compact_count(n: u64) -> String {
    if n >= 1_000_000_000 {
        format!("{:.1}B", n as f64 / 1_000_000_000.0)
    } else if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1_000.0)
    } else {
        format_int(n)
    }
}

pub(crate) fn format_int(n: u64) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(*b as char);
    }
    out
}

fn plural<'a>(count: u64, singular: &'a str, plural: &'a str) -> &'a str {
    if count == 1 {
        singular
    } else {
        plural
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previews_match_the_native_alerts_and_identify_the_test() {
        let coach = example(true);
        let usage = example(false);
        let c = copy::copy();
        assert_ne!(coach.title, c.desktop.alert_title);
        assert!(coach.title.contains(&c.desktop.alert_title));
        assert!(usage.title.contains(&c.brand.usage_alert_title));
        assert_ne!(usage.title, c.brand.usage_alert_title);
        assert!(coach
            .body
            .starts_with("4 turns used 40+ tool calls each (avg 56)."));
        assert!(coach
            .body
            .ends_with(&c.coach.rules["runaway-agent-loops"].how_to_improve));
        assert!(usage.body.contains("$1.25, 120.0K tokens, 25 calls"));
        for alert in [coach, usage] {
            assert!(!alert.title.contains('{'));
            assert!(!alert.body.contains('{'));
        }
    }

    #[test]
    fn background_alert_body_formats_usage_delta() {
        let body = background_alert_body(BackgroundUsageAlert {
            calls: 25,
            tokens: 120_000,
            cost_usd: 1.25,
        });

        assert_eq!(
            body,
            "Usage jumped by $1.25, 120.0K tokens, 25 calls since the last alert baseline."
        );
    }

    #[test]
    fn background_alert_body_skips_zero_delta_parts() {
        let body = background_alert_body(BackgroundUsageAlert {
            calls: 1,
            tokens: 0,
            cost_usd: 0.0,
        });

        assert_eq!(
            body,
            "Usage jumped by 1 call since the last alert baseline."
        );
    }
}
