export function sync(input: Input, events: Ev[]) { const { users } = input;
 for (const e of events) { if (!input.users.some((u) => u.id === e.userId)) users.push(load(e)); } }
