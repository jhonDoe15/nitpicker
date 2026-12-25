export async function sync(state: State, events: Event[]) {
  for (const event of events) {
    await refresh(state);
    use(state.users.find((user) => user.id === event.userId));
  }
}