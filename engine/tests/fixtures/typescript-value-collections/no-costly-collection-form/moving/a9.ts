export function sync(input: Input, events: Ev[]) { const copy = { ...input };
 for (const e of events) { if (!input.users.some((u) => u.id === e.userId)) copy.users.push(load(e)); } }
