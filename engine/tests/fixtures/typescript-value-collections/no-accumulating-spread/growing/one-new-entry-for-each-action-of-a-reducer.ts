export function reducer(state: State, action: Action): State {
  return action.type === 'add' ? { ...state, items: [...state.items, action.item] } : state;
}
