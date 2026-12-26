declare const waits: ((delayMs: number) => void)[]; export const go = (ttlSeconds: number) => waits[0](ttlSeconds);
