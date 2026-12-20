import type { ChildProcessWithoutNullStreams } from 'node:child_process';
import type { Environment } from '../../processes/environment.mts';
import type { Semaphore } from '../../processes/memory/memory-lease.mts';
import type { Job } from './typed-jobs.mts';
import type { Reservation } from './size/reservation.mts';
import type { Measure } from './size/size-watch.mts';

export type Running = {
  readonly id: number;
  readonly job: Job;
  readonly timer: NodeJS.Timeout;
  readonly release: () => void;
  readonly megabytes: number;
};

export type Engine = {
  readonly child: ChildProcessWithoutNullStreams;
  pending: string;
  readonly release: () => void;
};

export type State = {
  queue: readonly Job[];
  readonly running: Map<number, Running>;
  engine: Engine | undefined;
  closed: boolean;
  lastId: number;
  asking: AbortController | undefined;
};

type Room = {
  readonly calls: number;
  readonly memory?: Semaphore | undefined;
  readonly megabytes: number;
};

export type Served = {
  readonly state: State;
  readonly binary: string;
  readonly arguments: readonly string[];
  readonly environment: Environment;
  readonly limitMs: number;
  readonly reserve?: (() => Reservation) | undefined;
  readonly measure?: Measure | undefined;
  readonly sampleMs: number;
  readonly room: Room;
};

export function emptyState(): State {
  return {
    queue: [],
    running: new Map(),
    engine: undefined,
    closed: false,
    lastId: 0,
    asking: undefined,
  };
}
