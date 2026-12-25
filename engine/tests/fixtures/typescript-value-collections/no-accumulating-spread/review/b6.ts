export function run(state: State, users: User[]) { for (const u of users) state.last = [...state.last, u].slice(-5); }
