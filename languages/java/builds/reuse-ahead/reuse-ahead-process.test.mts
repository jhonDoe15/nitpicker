import type * as ChildProcess from 'node:child_process';
import { EventEmitter } from 'node:events';
import { existsSync, readFileSync, rmSync } from 'node:fs';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { temporaryRootMaker } from '../../../../core/test-support/temporary-roots.mts';
import { HEARTBEAT_FILE, HEARTBEAT_MS, STATUS_FILE } from './reuse-files.mts';

const child = vi.hoisted(() => ({ spawn: vi.fn() }));

vi.mock('node:child_process', async (importOriginal) => ({
  ...(await importOriginal<typeof ChildProcess>()),
  spawn: child.spawn,
}));

const temporary = temporaryRootMaker('nitpicker-reuse-process-');
const PARENT = 4242;
const argv = process.argv;
const listeners = process.listeners('SIGTERM');

async function supervising(folder: string): Promise<EventEmitter & { kill: () => void }> {
  const spawned = Object.assign(new EventEmitter(), { kill: vi.fn() });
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
  for (const listener of process.listeners('SIGTERM')) {
    if (!listeners.includes(listener)) process.off('SIGTERM', listener);
  }
  vi.clearAllTimers();
  vi.useRealTimers();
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

  it('stops the computing process once the parent is gone', async () => {
    const spawned = await supervising(temporary());
    parentAnswers('ESRCH');

    expect(() => {
      vi.advanceTimersByTime(HEARTBEAT_MS);
    }).toThrow('exited');
    expect(spawned.kill).toHaveBeenCalledWith();
  });

  it('stops the computing process when the folder of the run is removed', async () => {
    const folder = temporary();
    const spawned = await supervising(folder);
    parentAnswers('EPERM');
    rmSync(folder, { recursive: true, force: true });

    expect(() => {
      vi.advanceTimersByTime(HEARTBEAT_MS);
    }).toThrow('The folder of the reuse facts run is gone');
    expect(spawned.kill).toHaveBeenCalledWith();
  });
});
