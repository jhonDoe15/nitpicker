export function latest(events: Event[]) {
  const last: Last[] = [];
  for (const event of events) {
    const at = last.findIndex((item) => item.key === event.key);
    if (at === -1) last.push({ key: event.key, event });
    else last[at] = { key: event.key, event };
  }
  return last;
}