// Include partially visible rows. A change in filters can shorten a list
// before the webview has clamped scrollTop or delivered a scroll event.
export function listWindow(length: number, rowHeight: number, top: number, size: number) {
  const buffer = 8;
  const offset = Math.max(0, Math.min(top, length * rowHeight - size));
  const start = Math.max(0, Math.floor(offset / rowHeight) - buffer);
  const end = Math.min(length, Math.ceil((offset + size) / rowHeight) + buffer);
  return { start, end };
}
