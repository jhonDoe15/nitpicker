export async function wait(state: State, id: string) { while (true) { await sleep(1); if (new Set(state.done).has(id)) { return; } } }
