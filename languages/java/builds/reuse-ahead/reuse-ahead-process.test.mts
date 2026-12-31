import type * as ChildProcess from 'node:child_process';
import { EventEmitter } from 'node:events';
import { existsSync, readFileSync, rmSync } from 'node:fs';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { eagerFiles } from '../../../../core/languages/test-support/language-closure.mts';
import { temporaryRootMaker } from '../../../../core/test-support/temporary-roots.mts';
import { SHARED_BUILD_DIRECTORY_ENVIRONMENT } from '../../../../shared/processes/run-folder/run-folder.mts';
import { HEARTBEAT_FILE, HEARTBEAT_MS, STATUS_FILE } from './reuse-files.mts';

const child = vi.hoisted(() => ({ spawn: vi.fn() }));

vi.mock('node:child_process', async (importOriginal) => ({
  ...(await importOriginal<typeof ChildProcess>()),
  spawn: child.spawn,
}));

const temporary = temporaryRootMaker('nitpicker-reuse-process-');
const PARENT = 4242;
const CHILD = 4343;
const argv = process.argv;
const SIGNALS: readonly NodeJS.Signals[] = ['SIGINT', 'SIGTERM', 'SIGHUP'];
const listeners = new Map(SIGNALS.map((signal) => [signal, process.listeners(signal)]));

async function supervising(folder: string): Promise<EventEmitter & { kill: () => void }> {
  const spawned = Object.assign(new EventEmitter(), { kill: vi.fn(), pid: CHILD });
  child.spawn.mockReturnValue(spawned);
  const program = path.join(import.meta.dirname, 'reuse-ahead-process.mts');
  process.argv = [process.execPath, program, String(PARENT), folder];
  vi.resetModules();
  await import('./reuse-ahead-process.mts');
  return spawned;
}

function parentAnswers(code: string): void {
  vi.spyOn(process, 'kill').mockImplementation(() => {
    throw Object.assign(new Error(code), { code });
  });
}

function status(folder: string): string {
  return readFileSync(path.join(folder, STATUS_FILE), 'utf8');
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.spyOn(process, 'exit').mockImplementation(() => {
    throw new Error('exited');
  });
});

afterEach(() => {
  process.argv = argv;
  for (const [signal, known] of listeners) {
    for (const listener of process.listeners(signal)) {
      if (!known.includes(listener)) process.off(signal, listener);
    }
  }
  vi.clearAllTimers();
  vi.useRealTimers();
  vi.unstubAllEnvs();
  vi.restoreAllMocks();
});

describe('the supervisor of a reuse facts run', () => {
  it.each([
    [0, '{"passed":true}'],
    [1, '{"passed":false}'],
  ])('records how the computing process ended with code %s', async (code, written) => {
    const folder = temporary();
    const spawned = await supervising(folder);

    spawned.emit('exit', code);

    expect(status(folder)).toBe(written);
    expect(existsSync(path.join(folder, HEARTBEAT_FILE))).toBe(true);
  });

  it('records a computing process that did not start', async () => {
    const folder = temporary();
    const spawned = await supervising(folder);

    spawned.emit('error', new Error('spawn ENOENT'));

    expect(status(folder)).toBe('{"passed":false}');
  });

  it('keeps going while the parent lives, also as a process of another user', async () => {
    const spawned = await supervising(temporary());
    parentAnswers('EPERM');

    vi.advanceTimersByTime(HEARTBEAT_MS);

    expect(spawned.kill).not.toHaveBeenCalled();
  });

  it('gives the computing process a group of its own and the folder for its files', async () => {
    vi.stubEnv(SHARED_BUILD_DIRECTORY_ENVIRONMENT, undefined);
    const folder = temporary();

    await supervising(folder);

    expect(child.spawn).toHaveBeenLastCalledWith(
      process.execPath,
      expect.arrayContaining([folder]),
      expect.objectContaining({
        detached: true,
        env: { ...process.env, [SHARED_BUILD_DIRECTORY_ENVIRONMENT]: folder },
      }),
    );
  });

  it.each(SIGNALS)('ends the computing process and what it started on %s', async (signal) => {
    const folder = temporary();
    await supervising(folder);
    parentAnswers('ESRCH');

    expect(() => process.emit(signal)).toThrow('exited');
    expect(process.kill).toHaveBeenCalledWith(-CHILD, 'SIGKILL');
    expect(existsSync(folder)).toBe(false);
  });

  it('stops the computing process once the parent is gone', async () => {
    const folder = temporary();
    await supervising(folder);
    parentAnswers('ESRCH');

    expect(() => {
      vi.advanceTimersByTime(HEARTBEAT_MS);
    }).toThrow('exited');
    expect(process.kill).toHaveBeenCalledWith(-CHILD, 'SIGKILL');
    expect(existsSync(folder)).toBe(false);
  });

  it('stops the computing process when the folder of the run is removed', async () => {
    const folder = temporary();
    const spawned = await supervising(folder);
    parentAnswers('EPERM');
    rmSync(folder, { recursive: true, force: true });

    expect(() => {
      vi.advanceTimersByTime(HEARTBEAT_MS);
    }).toThrow('The folder of the reuse facts run is gone');
    expect(spawned.kill).toHaveBeenCalledWith('SIGKILL');
  });
});

describe('the supervisor of a helper', () => {
  it('loads none of the compute code', () => {
    const root = path.resolve(import.meta.dirname, '../../../..');
    const files = eagerFiles(root, 'languages/java/builds/reuse-ahead/reuse-ahead-process.mts');
    const computing =
      /\/(?:reuse-ahead|reuse-ahead-compute|reuse-request|planned-request|notice-scope|frozen-checks)\.mts$/u;

    expect(files).toContain('languages/java/builds/reuse-ahead/reuse-files.mts');
    expect(files.filter((file) => computing.test(file))).toEqual([]);
  });
});
