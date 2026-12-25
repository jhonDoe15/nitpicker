function known(done: string[], id: string) { return new Set(done).has(id); }
export async function wait(state: State, id: string) { do { await sleep(1); } while (!known(state.done, id)); }
