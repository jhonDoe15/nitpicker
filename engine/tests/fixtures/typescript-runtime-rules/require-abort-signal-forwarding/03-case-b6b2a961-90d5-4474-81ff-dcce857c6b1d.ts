declare function sleep(ms: number, options?: { signal?: AbortSignal }): Promise<void>;
declare function claimNext(options?: { signal?: AbortSignal }): Promise<string>;
declare function watch(path: string, signal: AbortSignal): Promise<void>;
declare function plain(path: string): Promise<void>;
declare function run(job: string): Promise<void>;
async function f(signal: AbortSignal) { const gone = new Promise((r) => signal.addEventListener("abort", r)); while (true) { await Promise.race([run("a"), gone]); } }