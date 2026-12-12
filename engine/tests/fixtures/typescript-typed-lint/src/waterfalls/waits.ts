declare function startReport(files: string[]): Promise<string>;
declare function startEither(): Promise<string> | Promise<number>;
declare function startPlain(): string;
declare function listNames(report?: string): Promise<string[]>;
declare function measureAll(files: string[]): number;
declare function merge(...parts: (string | string[] | number)[]): string;
declare function cleanup(): void;
declare function startServer(): Promise<string>;

const SPLIT = 'a b';

export async function earlyWait(files: string[]) {
  const reportJob = startReport(files);
  const report = await reportJob;
  const names = await listNames();
  const sizes = measureAll(files);
  return merge(report, names, sizes);
}

export async function earlyUnion(files: string[]) {
  const job = startEither();
  const result = await job;
  cleanup();
  cleanup();
  return merge(result, files, SPLIT);
}

export class Collector {
  job?: Promise<string>;
  async collect(files: string[]) {
    this.job = startReport(files);
    const report = await this.job;
    const names = await listNames();
    const sizes = measureAll(files);
    return merge(report, names, sizes);
  }
}

export async function usedSoon(files: string[]) {
  const reportJob = startReport(files);
  const report = await reportJob;
  return merge(report, files);
}

export async function notAPromise(files: string[]) {
  const job = startPlain();
  const report = await job;
  cleanup();
  cleanup();
  return merge(report, files);
}

export async function synchronizing(files: string[]) {
  const ready = startServer();
  const server = await ready;
  cleanup();
  cleanup();
  return merge(server, files);
}

export async function guarded(files: string[]) {
  const reportJob = startReport(files);
  try {
    const report = await reportJob;
    cleanup();
    cleanup();
    return merge(report, files);
  } finally {
    cleanup();
  }
}

export async function taskUsedBetween(files: string[]) {
  const reportJob = startReport(files);
  const report = await reportJob;
  const names = await listNames();
  reportJob.catch(() => undefined);
  return merge(report, names);
}

export async function leavesBetween(files: string[]) {
  const reportJob = startReport(files);
  const report = await reportJob;
  if (!files) return;
  cleanup();
  return merge(report, files);
}
