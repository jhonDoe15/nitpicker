import { captureException } from './monitoring';
import { getErrorMessage, toError } from './errors';

declare const logger: Record<'warn' | 'error', (...parts: unknown[]) => void>;
declare function sync(id: string): void;
declare function read(id: string): string;

export function textFirst(id: string): void {
  try {
    sync(id);
  } catch (error) { // swallowed
    const message = error instanceof Error ? error.message : String(error);
    logger.error(`sync of ${id} failed: ${message}`);
  }
}

export function destructured(id: string): void {
  try {
    sync(id);
  } catch (error) { // swallowed
    const { message, stack } = error as Error;
    console.error(message);
    console.error(stack);
  }
}

export function twoSteps(id: string): string | undefined {
  try {
    return read(id);
  } catch (error) { // swallowed
    const failure = error as Error;
    const text = failure.message.trim();
    console.warn(text);
    return undefined;
  }
}

export function converted(id: string): void {
  try {
    sync(id);
  } catch (cause) { // swallowed
    const error = toError(cause);
    logger.warn(error.message);
    const text = getErrorMessage(cause);
    logger.warn(text);
  }
}

export function shapeOnly(id: string): void {
  try {
    sync(id);
  } catch (error) { // swallowed
    if (error instanceof Error) {
      console.error(error.message);
    } else {
      console.error('unknown failure', error);
    }
  }
}

export function guardedLog(id: string): string[] {
  try {
    return [read(id)];
  } catch (error) { // swallowed
    if (typeof error === 'object' && error !== null && 'message' in error) logger.error(String(error.message));
    return [];
  }
}

export function severalSteps(ids: string[]): void {
  for (const id of ids) {
    try {
      sync(id);
    } catch (error) { // swallowed
      const parts = [`sync of ${id}`];
      parts.push(String(error));
      console.error(parts.join(': '));
      continue;
    }
  }
}

export function toStderr(id: string): string | null {
  try {
    return read(id);
  } catch (error) { // swallowed
    process.stderr.write(`${String(error)}\n`);
    return null;
  }
}

export function textIsReturned(id: string): string {
  try {
    return read(id);
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    logger.error(message);
    return message;
  }
}

export function textIsKept(id: string, failures: string[]): void {
  try {
    sync(id);
  } catch (error) {
    const message = String(error);
    logger.error(message);
    failures.push(`${id}: ${message}`);
  }
}

export function sentToMonitoring(id: string): void {
  try {
    sync(id);
  } catch (error) {
    const eventId = captureException(error);
    logger.error(`reported as ${eventId}`);
  }
}

export function expectedKind(id: string): void {
  try {
    sync(id);
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code !== 'ENOENT') {
      logger.warn(`could not sync ${id}`, error);
    }
  }
}

export function expectedClass(id: string): void {
  try {
    sync(id);
  } catch (error) {
    if (error instanceof RangeError) return;
    console.error(error);
  }
}

export function rethrowsOthers(id: string): void {
  try {
    sync(id);
  } catch (error) {
    const failure = error as Error;
    if (failure.name !== 'AbortError') throw new Error('sync failed', { cause: failure });
  }
}

export function shapeThenAnswer(id: string): string {
  try {
    return read(id);
  } catch (error) {
    if (error instanceof Error) return `failed: ${error.message}`;
    return 'failed';
  }
}
