export function run(state: State, users: User[]) { for (const u of users) { for (const r of u.roles) { if (r.on) { state.items = [...state.items, r]; break; } } } }
