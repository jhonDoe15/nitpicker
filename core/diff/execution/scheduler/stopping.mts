import {
  TROUBLESHOOTING_ANCHORS,
  troubleshootingError,
} from '../../../../shared/messages/troubleshooting.mts';
import { FORCE_KILL_DELAY_MS, stopActiveChildren } from '../processes/children.mts';

const SHUTDOWN_SIGNALS: readonly NodeJS.Signals[] = ['SIGINT', 'SIGTERM', 'SIGHUP'];

const STOPPED_EXIT_CODE = 2;

export async function untilShutdown<T>(operation: (signal: AbortSignal) => Promise<T>): Promise<T> {
  const controller = new AbortController();
  const received: NodeJS.Signals[] = [];
  const listeners = SHUTDOWN_SIGNALS.map((name) => {
    function listener(): void {
      if (received.length === 0) {
        received.push(name);
        controller.abort();
        stopActiveChildren({ forceKillDelayMs: FORCE_KILL_DELAY_MS });
      }
    }
    process.on(name, listener);
    return { name, listener };
  });
  try {
    const result = await operation(controller.signal);
    const [stopped] = received;
    if (stopped !== undefined) {
      throw troubleshootingError(
        `Analyzer scheduler stopped by ${stopped}`,
        TROUBLESHOOTING_ANCHORS.runStopped,
      );
    }
    return result;
  } finally {
    for (const { name, listener } of listeners) {
      process.off(name, listener);
    }
    const [stopped] = received;
    if (stopped !== undefined) {
      process.exitCode = STOPPED_EXIT_CODE;
      process.kill(process.pid, stopped);
    }
  }
}

export async function withinDeadline<T>(
  deadlineMs: number,
  stop: AbortSignal,
  operation: (signal: AbortSignal) => Promise<T>,
): Promise<T> {
  const deadline = new AbortController();
  const timer = setTimeout(() => {
    deadline.abort();
  }, deadlineMs);
  try {
    const result = await operation(AbortSignal.any([stop, deadline.signal]));
    if (deadline.signal.aborted) {
      throw troubleshootingError(
        `Analyzer scheduler timed out after ${String(deadlineMs)} ms`,
        TROUBLESHOOTING_ANCHORS.runStopped,
      );
    }
    return result;
  } finally {
    clearTimeout(timer);
  }
}
