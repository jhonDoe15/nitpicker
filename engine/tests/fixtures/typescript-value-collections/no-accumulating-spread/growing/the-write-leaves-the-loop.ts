export function first(state: State, users: User[]) {
  for (const user of users) {
    if (user.admin) {
      state.admins = [...state.admins, user];
      break;
    }
  }
}
