export async function run(state: State) { for (let i = 0; i < 3; i++) { state.log = [...state.log, i]; } }
