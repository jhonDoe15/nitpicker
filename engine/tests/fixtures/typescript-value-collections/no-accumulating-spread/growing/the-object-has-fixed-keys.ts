export function run(state: State, steps: Step[]) {
  for (const step of steps) state.totals = { ...state.totals, last: step.id };
}
