declare function sleep(ms: number, options?: { signal?: AbortSignal }): Promise<void>;
declare function claimNext(options?: { signal?: AbortSignal }): Promise<string>;
declare function watch(path: string, signal: AbortSignal): Promise<void>;
declare function plain(path: string): Promise<void>;
declare function run(job: string): Promise<void>;
async function f(signal: AbortSignal) { while (true) { await sleep(1, { signal }); await run("a"); } }