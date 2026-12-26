import { afterEach, beforeEach, vi } from 'vitest';

function swallowSelfSignals(): () => void {
  const signalled = process.kill.bind(process);
  const exitCode = process.exitCode;
  const spy = vi
    .spyOn(process, 'kill')
    .mockImplementation((pid, signal) => pid === process.pid || signalled(pid, signal));
  function ignore(): void {
    return undefined;
  }
  process.on('SIGTERM', ignore);
  return () => {
    process.off('SIGTERM', ignore);
    spy.mockRestore();
    process.exitCode = exitCode;
  };
}

function noRestore(): void {
  return undefined;
}

export function useSelfSignalsSwallowed(): void {
  let restore: () => void = noRestore;
  beforeEach(() => {
    restore = swallowSelfSignals();
  });
  afterEach(() => {
    restore();
  });
}
