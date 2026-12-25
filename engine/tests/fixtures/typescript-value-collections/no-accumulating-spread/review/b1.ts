export function run(state: State, users: User[], history: User[][]) { for (const u of users) { state.items = [...state.items, u]; history.push(state.items); } }
