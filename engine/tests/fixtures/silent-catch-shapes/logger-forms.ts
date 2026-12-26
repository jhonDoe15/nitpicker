import createDebug from 'debug';

const debug = createDebug('app:sync');
const trace = createDebug('app:trace');
declare const DEBUG_BUILD: boolean;
declare const logger: Record<string, ((...parts: unknown[]) => void) | undefined>;
declare function sync(id: string): void;

export function debugFunction(id: string): void {
  try {
    sync(id);
  } catch (error) { // swallowed
    debug('sync failed %o', error);
  }
}

export function debugByAnotherName(id: string): void {
  try {
    sync(id);
  } catch (error) { // swallowed
    trace(error);
  }
}

export function computedLevel(id: string, level: string): void {
  try {
    sync(id);
  } catch (error) { // swallowed
    logger[level]?.(error);
  }
}

export class Client {
  #logger: Console = console;
  readonly #failures = new Map<string, unknown>();
  readonly debug: Console = console;

  privateLogger(id: string): void {
    try {
      sync(id);
    } catch (error) { // swallowed
      this.#logger.error('sync failed', error);
    }
  }

  debugLogger(id: string): void {
    try {
      sync(id);
    } catch (error) { // swallowed
      if (DEBUG_BUILD) this.debug.warn('sync failed', error);
    }
  }

  privateStore(id: string): void {
    try {
      sync(id);
    } catch (error) {
      this.#failures.set(id, error);
    }
  }
}

export function notALogger(id: string, dialog: { error(cause: unknown): void }): void {
  try {
    sync(id);
  } catch (error) {
    dialog.error(error);
  }
}

export function streamNotLogger(id: string, observer: { error(cause: unknown): void }): void {
  try {
    sync(id);
  } catch (error) {
    observer.error(error);
  }
}
