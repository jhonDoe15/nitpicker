export function mark(state: State, ids: string[]) {
  for (const id of ids) state.byId[id] = { ...state.byId[id], [state.key]: true };
}
