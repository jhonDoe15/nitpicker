export function run(state: State, users: User[]) { users.forEach((user) => { state.items = [...state.items, user]; return; }); }
