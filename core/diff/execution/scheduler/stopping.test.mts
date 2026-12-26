import { afterEach, describe, expect, it, vi } from 'vitest';
import { untilShutdown, withinDeadline } from './stopping.mts';

function untilAborted(signal: AbortSignal): Promise<string> {
  return new Promise((resolve) => {
    signal.addEventListener('abort', () => {
      resolve('stopped');
    });
  });
}

describe('withinDeadline', () => {
  it('stops the operation and fails when the deadline passes first', async () => {
    await expect(withinDeadline(20, new AbortController().signal, untilAborted)).rejects.toThrow(
      'Analyzer scheduler timed out after 20 ms',
    );
  });

  it('passes a stop on and returns what the stopped operation returns', async () => {
    const stop = new AbortController();
    const result = withinDeadline(60_000, stop.signal, untilAborted);
    stop.abort();

    await expect(result).resolves.toBe('stopped');
  });

  it('returns the result of an operation that finishes in time', async () => {
    await expect(
      withinDeadline(60_000, new AbortController().signal, () => Promise.resolve('done')),
    ).resolves.toBe('done');
  });
});

describe('untilShutdown', () => {
  const exitCode = process.exitCode;

  afterEach(() => {
    vi.restoreAllMocks();
    process.exitCode = exitCode;
  });

  it('stops the run on SIGTERM, fails it, and raises the signal again once its listeners are gone', async () => {
    const before = process.listenerCount('SIGTERM');
    const raised: unknown[] = [];
    vi.spyOn(process, 'kill').mockImplementation((pid, signal) => {
      raised.push([pid, signal]);
      return true;
    });

    const run = untilShutdown(untilAborted);
    process.emit('SIGTERM');
    process.emit('SIGTERM');

    await expect(run).rejects.toThrow('Analyzer scheduler stopped by SIGTERM');
    expect(raised).toEqual([[process.pid, 'SIGTERM']]);
    expect(process.exitCode).toBe(2);
    expect(process.listenerCount('SIGTERM')).toBe(before);
  });

  it('stops the run when its terminal closes', async () => {
    const raised: unknown[] = [];
    vi.spyOn(process, 'kill').mockImplementation((pid, signal) => {
      raised.push([pid, signal]);
      return true;
    });

    const run = untilShutdown(untilAborted);
    process.emit('SIGHUP');

    await expect(run).rejects.toThrow('Analyzer scheduler stopped by SIGHUP');
    expect(raised).toEqual([[process.pid, 'SIGHUP']]);
  });

  it('returns the result and leaves no listener behind when no signal comes', async () => {
    const before = [process.listenerCount('SIGINT'), process.listenerCount('SIGTERM')];

    await expect(untilShutdown(() => Promise.resolve('done'))).resolves.toBe('done');
    expect([process.listenerCount('SIGINT'), process.listenerCount('SIGTERM')]).toEqual(before);
  });
});
