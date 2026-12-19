import type { Socket } from 'node:net';

export type Job = { readonly socket: Socket; readonly line: string };

type Queued = { queue: readonly Job[] };

export function takeLiveJob(state: Queued): Job | undefined {
  const index = state.queue.findIndex(({ socket }) => !socket.destroyed);
  const job = state.queue[index];
  state.queue = index < 0 ? [] : state.queue.slice(index + 1);
  return job;
}

export function withLiveJob(state: Queued, use: (job: Job) => void): void {
  const job = takeLiveJob(state);
  if (job !== undefined) {
    use(job);
  }
}

/** The job's JSON object with its number as the first field, so the engine's answer names the job it answers. */
export function numbered(line: string, id: number): string | undefined {
  const body = line.trim();
  if (!(body.startsWith('{') && body.endsWith('}'))) {
    return undefined;
  }
  const rest = body.slice(1).trimStart();
  return `{"id":${String(id)}${rest.startsWith('}') ? '' : ','}${rest}`;
}
