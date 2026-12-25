function known(done: string[], id: string) { return new Set(done).has(id); }
export async function wait(state: State, id: string) { while (true) { await sleep(1); if (known(state.done, id)) { return; } } }
