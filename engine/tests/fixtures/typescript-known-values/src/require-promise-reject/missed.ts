interface ErrnoException extends Error { code?: string }
declare class Emitter { on(event: string, listener: (...values: unknown[]) => void): this; }
declare class Socket extends Emitter { write(data: string): void; }
declare class FileStream extends Emitter { path: string; }
declare const server: { close(callback?: (err?: Error) => void): void };
declare const rl: { question(query: string, callback: (answer: string) => void): void };
declare function readFile(path: string, done: (failure: ErrnoException | null, data: string) => void): void;
export const stop = () => new Promise<unknown>((resolve, reject) => { rl.question("?", reject); server.close(resolve); });
