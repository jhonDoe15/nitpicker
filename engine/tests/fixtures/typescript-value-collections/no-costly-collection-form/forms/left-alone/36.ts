export function walk(state: State, events: Event[]) {
  for (const event of events) {
    use(state.users.find((user) => user.id === event.userId));
    state = state.next;
  }
}