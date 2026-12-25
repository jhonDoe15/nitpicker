export function run(state: State, users: User[]) { return users.map((user) => { state.items = [...state.items, user]; return user.id; }); }
