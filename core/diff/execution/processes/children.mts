import { ChildProcess } from 'node:child_process';
import { fieldOf } from '../../../../shared/values/readers.mts';

export const FORCE_KILL_DELAY_MS = 1_000;

const SHUTDOWN_SIGNALS: readonly NodeJS.Signals[] = ['SIGINT', 'SIGTERM'];

const activeChildren = new Set();

export function trackChild(child: ChildProcess): void {
  activeChildren.add(child);
}

export function untrackChild(child: ChildProcess): void {
  activeChildren.delete(child);
}

export function signalChildProcess(
  child: ChildProcess,
  signal: NodeJS.Signals,
): { readonly kind: string; readonly error: unknown } | undefined {
  if (child.pid === undefined) {
    return undefined;
  }
  if (process.platform !== 'win32' && signalProcessGroup(child.pid, signal)) {
    return undefined;
  }
  try {
    child.kill(signal);
  } catch (error) {
    return { kind: 'signal-failed', error };
  }
  return undefined;
}

function signalActiveChildren(signal: NodeJS.Signals): void {
  for (const child of activeChildren) {
    if (child instanceof ChildProcess) {
      signalChildProcess(child, signal);
    }
  }
}

export function installShutdownHandlers(
  shutdownController: AbortController,
  { forceKillDelayMs = FORCE_KILL_DELAY_MS }: { readonly forceKillDelayMs?: number } = {},
): void {
  let isShuttingDown = false;
  for (const signal of SHUTDOWN_SIGNALS) {
    process.on(signal, () => {
      if (isShuttingDown) {
        return;
      }
      isShuttingDown = true;
      process.exitCode = 2;
      shutdownController.abort();
      signalActiveChildren('SIGTERM');
      const forceKillTimeout = setTimeout(() => {
        signalActiveChildren('SIGKILL');
      }, forceKillDelayMs);
      forceKillTimeout.unref();
    });
  }
}

function signalProcessGroup(pid: number, signal: NodeJS.Signals): boolean {
  try {
    process.kill(-pid, signal);
    return true;
  } catch (error) {
    return fieldOf(error, 'code') === 'ESRCH';
  }
}
