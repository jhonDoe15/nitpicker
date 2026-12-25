import { logAndExit, logError, logout, tracker } from './support';

declare const logger: { error(...parts: unknown[]): void };
declare function sync(id: string): void;
const lost: unknown[] = [];

export function localHelper(id: string): void {
  try {
    sync(id);
  } catch (error) { // swallowed
    report(id, error);
  }
}

export function helperOfHelper(id: string): void {
  try {
    sync(id);
  } catch (error) { // swallowed
    warnAbout(error);
  }
}

export function helperGetsText(id: string): void {
  try {
    sync(id);
  } catch (error) { // swallowed
    report(id, (error as Error).message);
  }
}

export function importedHelper(id: string): boolean | undefined {
  try {
    sync(id);
    return true;
  } catch (error) { // swallowed
    logError(error);
    return undefined;
  }
}

export function importedMember(id: string): void {
  try {
    sync(id);
  } catch (error) { // swallowed
    tracker.logFailure(id, error);
  }
}

export function keepsIt(id: string): void {
  try {
    sync(id);
  } catch (error) {
    remember(error);
  }
}

export function logsAndKeepsIt(id: string): void {
  try {
    sync(id);
  } catch (error) {
    logAndRemember(error);
  }
}

export function localNameWins(id: string): void {
  try {
    sync(id);
  } catch (error) {
    logFatal(error);
  }
}

export function importedDoesMore(id: string): void {
  try {
    sync(id);
  } catch (error) {
    logAndExit(error);
  }
}

export function notALog(id: string): void {
  try {
    sync(id);
  } catch (error) {
    logout(error);
  }
}

export function answerOfHelper(id: string): unknown {
  try {
    return sync(id);
  } catch (error) {
    return describe(error);
  }
}

export class Worker {
  run(id: string): void {
    try {
      sync(id);
    } catch (error) { // swallowed
      this.warn(error);
    }
  }

  stop(id: string): void {
    try {
      sync(id);
    } catch (error) {
      this.fail(error);
    }
  }

  private warn(error: unknown): void {
    logger.error('worker', error);
  }

  private fail(error: unknown): void {
    logger.error('worker', error);
    lost.push(error);
  }
}

function report(id: string, error: unknown): void {
  const text = String(error);
  logger.error(`${id}: ${text}`);
}

const warnAbout = (error: unknown): void => {
  report('unknown', error);
};

function remember(error: unknown): void {
  lost.push(error);
}

function logAndRemember(error: unknown): void {
  logger.error(error);
  remember(error);
}

function logFatal(error: unknown): never {
  logger.error(error);
  throw new Error('fatal', { cause: error });
}

function describe(error: unknown): { failure: string } {
  logger.error(error);
  return { failure: String(error) };
}
