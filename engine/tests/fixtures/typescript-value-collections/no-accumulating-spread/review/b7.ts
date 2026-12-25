export function run(state: State, users: User[]) { for (const u of users) { state.last = [...state.last, u]; if (state.last.length > 5) state.last.shift(); } }
