import { describe, expect, it } from 'vitest';
import { hasEnded, isAlive, isZombie, type ProcessTable } from './process-alive.mts';

const MISSING_PID = 999_999_999;

function table(platform: NodeJS.Platform, state: string): ProcessTable {
  return {
    platform,
    read: (file) => `7 (node) helper) ${state} 1 ${file}`,
    listed: () => `${state}+\n`,
  };
}

describe('telling an ended process from a running one', () => {
  it('reads the state after the process name in /proc', () => {
    expect([
      isZombie(process.pid, table('linux', 'Z')),
      isZombie(process.pid, table('linux', 'S')),
    ]).toEqual([true, false]);
  });

  it('takes a process that cannot be looked up for one that is no zombie', () => {
    const unreadable: ProcessTable = {
      platform: 'linux',
      read: () => {
        throw new Error('no /proc');
      },
      listed: () => '',
    };

    expect(isZombie(process.pid, unreadable)).toBe(false);
  });

  it('counts a running process as alive, and neither a zombie nor a missing one', () => {
    expect([
      isAlive(process.pid),
      isAlive(process.pid, table('linux', 'Z')),
      isAlive(MISSING_PID),
    ]).toEqual([true, false, false]);
  });

  it('asks ps on macOS only to tell whether a process a signal still reaches has ended', () => {
    const noProc = (state: string): ProcessTable => ({
      ...table('darwin', state),
      read: () => '',
    });

    expect([
      hasEnded(process.pid, noProc('Z')),
      hasEnded(process.pid, noProc('S')),
      hasEnded(MISSING_PID, noProc('S')),
      isAlive(process.pid, noProc('Z')),
    ]).toEqual([true, false, true, true]);
  });
});
