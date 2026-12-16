// Evenly spaced *indices*, including the first and last bucket. A single
// label budget keeps hourly, daily and weekly axes readable on narrow plots.
export function ticks(length: number, width: number, spacing = 82) {
  if (length < 2) return length ? [0] : [];
  const n = Math.min(length, Math.max(2, Math.floor(width / spacing)));
  return Array.from({ length: n }, (_, i) => Math.round((i * (length - 1)) / (n - 1)));
}

export function bucketAt(ratio: number, length: number) {
  if (!length) return -1;
  return Math.max(0, Math.min(length - 1, Math.floor(ratio * length)));
}

const monthFormat = new Intl.DateTimeFormat(undefined, { month: 'short', year: '2-digit' });
const dateFormat = new Intl.DateTimeFormat(undefined, { day: 'numeric', month: 'short' });
const fullDate = new Intl.DateTimeFormat(undefined, { day: 'numeric', month: 'short', year: 'numeric' });
export function chartDate(label: string, short = false) {
  if (!label) return '';
  if (/^\d{4}-\d\d$/.test(label)) return monthFormat.format(new Date(label + '-01T12:00:00'));
  if (/^\d{4}-\d\d-\d\d$/.test(label)) {
    return (short ? dateFormat : fullDate).format(new Date(label + 'T12:00:00'));
  }
  const parts = label.split('/');
  if (parts.length === 2 && parts.every((day) => /^\d{4}-\d\d-\d\d$/.test(day))) {
    const [a, b] = parts.map((day) => new Date(day + 'T12:00:00'));
    if (short) return dateFormat.format(a);
    if (parts[0] === parts[1]) return fullDate.format(a);
    return fullDate.formatRange(a, b);
  }
  const match = /^(\d\d)-(\d\d)(?: (\d\dh))?$/.exec(label);
  if (!match) return label;
  const date = dateFormat.format(new Date(2000, Number(match[1]) - 1, Number(match[2])));
  return match[3] ? date + ' · ' + match[3] : date;
}

// The shared daily labels omit years for the terminal. The weekly series
// supplies the first local date, even when the first week is partial.
export function calendarDays(firstWeek: string, length: number) {
  const day = new Date(firstWeek.split('/')[0] + 'T12:00:00Z');
  return Array.from({ length }, () => {
    const label = day.toISOString().slice(0, 10);
    day.setUTCDate(day.getUTCDate() + 1);
    return label;
  });
}

// Keyboard navigation for lists whose buttons change an adjacent detail view.
export function browseRows(event: KeyboardEvent) {
  if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
  if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return;
  const row = event.currentTarget as HTMLButtonElement;
  const buttons = Array.from(
    row.parentElement!.querySelectorAll<HTMLButtonElement>(':scope > button:enabled')
  );
  const i = buttons.indexOf(row);
  const target =
    event.key === 'Home'
      ? 0
      : event.key === 'End'
        ? buttons.length - 1
        : i + (event.key === 'ArrowDown' ? 1 : -1);
  event.preventDefault();
  buttons[target]?.focus();
  buttons[target]?.click();
}
