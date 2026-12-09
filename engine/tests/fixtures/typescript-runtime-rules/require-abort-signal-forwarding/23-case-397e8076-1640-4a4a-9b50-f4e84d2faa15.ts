declare function sleep(ms: number, options?: { signal?: AbortSignal }): Promise<void>;
declare function claimNext(options?: { signal?: AbortSignal }): Promise<string>;
declare function watch(path: string, signal: AbortSignal): Promise<void>;
declare function plain(path: string): Promise<void>;
declare function run(job: string): Promise<void>;
class A { async f(signal: AbortSignal) { await this.g(); } async g(s?: AbortSignal) {} }