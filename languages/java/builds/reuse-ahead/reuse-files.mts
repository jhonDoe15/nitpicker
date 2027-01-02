import { Socket } from 'node:net';
import type { ChildProcess } from 'node:child_process';
import { existsSync, statSync } from 'node:fs';
import path from 'node:path';
import { pause } from '../../../../shared/engine/module/session/session-launch.mts';
import { removeQuietly } from '../../../../shared/values/cleanup/remove-quietly.mts';
import type { ReusePart } from '../../adapters/reuse/jvm-reuse-types.mts';
import { findingsOf } from '../../adapters/typed/java-values.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';

export const REQUEST_FILE = 'request.json';
export const RESULT_FILE = 'result.json';
export const STATUS_FILE = 'status.json';
export const HEARTBEAT_FILE = 'heartbeat';
export const PLANNED_FILE = 'planned.json';
export const GRADLE_PLAN_FILE = 'gradle-plan.json';
export const STAMPS_FILE = 'stamps.json';
export const HEARTBEAT_MS = 1000;
const POLL_MS = 50;
export const SILENCE_LIMIT_MS = 30 * HEARTBEAT_MS;
export const WAIT_LIMIT_MS = 600 * HEARTBEAT_MS;

export function pollsWhile(isWaiting: () => boolean, milliseconds: number): Iterable<number> {
  return {
    [Symbol.iterator]: () => ({
      next: (): IteratorResult<number, undefined> =>
        isWaiting() ? { done: false, value: milliseconds } : { done: true, value: undefined },
    }),
  };
}

function listIn(value: unknown, key: string): readonly unknown[] | undefined {
  const list = fieldOf(value, key);
  return Array.isArray(list) ? list : undefined;
}

export function reusePartOf(value: unknown): ReusePart | undefined {
  const usage = fieldOf(value, 'usage');
  const modules = listIn(usage, 'modules');
  const packages = listIn(usage, 'packages');
  const imports = listIn(usage, 'imports');
  if (modules === undefined || packages === undefined || imports === undefined) {
    return undefined;
  }
  return {
    findings: findingsOf(fieldOf(value, 'findings')),
    entryFindings: findingsOf(fieldOf(value, 'entryFindings')),
    usage: { modules, packages, imports },
  };
}

export type Launch = (folder: string) => ChildProcess;
export type Started = {
  readonly folder: string;
  readonly child: ChildProcess;
  readonly since: number;
  readonly part: string;
  readonly planFile?: string;
  readonly kind?: 'engine';
};

function startedRuns() {
  const runs = new Map<string, Started>();
  return {
    has: (request: string): boolean => runs.has(request),
    get: (request: string): Started | undefined => runs.get(request),
    add(request: string, run: Started): void {
      runs.set(request, run);
    },
    take(request: string): Started | undefined {
      const run = runs.get(request);
      runs.delete(request);
      return run;
    },
    takeAll(part?: string): Started[] {
      const taken = [...runs].filter(([, run]) => part === undefined || run.part === part);
      for (const [request] of taken) {
        runs.delete(request);
      }
      return taken.map(([, run]) => run);
    },
  };
}

export const started = startedRuns();

export function launchIn(folder: string, launch: Launch): ChildProcess {
  const child = launch(folder);
  child.on('error', () => undefined);
  child.unref();
  return child;
}

export function stop({ folder, child }: Started): void {
  if (child.stdin instanceof Socket) {
    child.stdin.destroy();
  } else if (child.pid !== undefined && child.exitCode === null && child.signalCode === null) {
    child.kill();
  }
  removeQuietly(folder);
}

const ENGINE_START_LIMIT_MS = 5 * HEARTBEAT_MS;

export function isRunning({ folder, since, kind }: Started): boolean {
  const beat = path.join(folder, HEARTBEAT_FILE);
  const last = existsSync(beat) ? statSync(beat).mtimeMs : since;
  const silent = kind === 'engine' && !existsSync(beat) ? ENGINE_START_LIMIT_MS : SILENCE_LIMIT_MS;
  return Date.now() - last < silent;
}

/** Waits until one of `files` of the run's folder exists, or the run is gone. */
export function awaitAny(run: Started, files: readonly string[]): void {
  const written = files.map((file) => path.join(run.folder, file));
  function waiting(): boolean {
    return !written.some((file) => existsSync(file)) && isRunning(run);
  }
  for (const milliseconds of pollsWhile(waiting, POLL_MS)) {
    pause(milliseconds);
  }
}
