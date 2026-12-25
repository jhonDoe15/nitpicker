export function sync(state: State, events: Event[]) {
  for (const event of events) {
    if (!state.users.some((user) => user.id === event.userId)) state.users.push(load(event));
  }
}