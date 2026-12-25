export async function wait(state: State, id: string) { while (!state.done) { await sleep(100); const job = state.jobs.find((j) => j.id === id); if (job) use(job); } }
