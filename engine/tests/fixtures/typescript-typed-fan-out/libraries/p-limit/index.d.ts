export type LimitFunction = <T>(work: () => Promise<T>) => Promise<T>;
export default function pLimit(concurrency: number): LimitFunction;
