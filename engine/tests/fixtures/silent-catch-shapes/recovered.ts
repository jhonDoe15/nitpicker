declare const logger: { warn(...parts: unknown[]): void };
declare const listeners: { onSyncError?(id: string): void; onDone(id: string): void };
declare function sync(id: string): void;
declare function fromNetwork(id: string): Promise<string>;
declare function fromCache(id: string): Promise<string>;
declare function defaultText(): string;
declare function restart(): void;
declare function logFailure(id: string): void;

export async function secondSource(id: string): Promise<string> {
  try {
    return await fromNetwork(id);
  } catch {
    return fromCache(id);
  }
}

export async function awaitedSecondSource(id: string): Promise<string> {
  try {
    return await fromNetwork(id);
  } catch (error) {
    logger.warn('network failed, reading the cache', error);
    return await fromCache(id);
  }
}

export function recovers(id: string): void {
  try {
    sync(id);
  } catch {
    restart();
  }
}

export function collects(ids: string[]): string[] {
  const failed: string[] = [];
  const rejected = new Set<string>();
  for (const id of ids) {
    try {
      sync(id);
    } catch {
      failed.push(id);
    }
    try {
      sync(id);
    } catch {
      rejected.add(id);
    }
  }
  return [...failed, ...rejected];
}

export function collectsOutcome(ids: string[]): { id: string; ok: boolean }[] {
  const results: { id: string; ok: boolean }[] = [];
  for (const id of ids) {
    try {
      sync(id);
      results.push({ id, ok: true });
    } catch {
      results.push({ id, ok: false });
    }
  }
  return results;
}

export function tellsListener(id: string): void {
  try {
    sync(id);
  } catch {
    listeners.onSyncError?.(id);
  }
}

export async function defaultFactory(id: string): Promise<string> {
  try {
    return await fromNetwork(id);
  } catch { // swallowed
    return defaultText();
  }
}

export async function wrappedDefault(id: string): Promise<string | null> {
  try {
    return await fromNetwork(id);
  } catch { // swallowed
    return Promise.resolve(null);
  }
}

export function helperOnlyLogs(id: string): void {
  try {
    sync(id);
  } catch { // swallowed
    logFailure(id);
  }
}

export function localHelperOnlyLogs(id: string): void {
  try {
    sync(id);
  } catch { // swallowed
    mention(id);
  }
}

export function forgets(id: string, seen: string[]): void {
  try {
    sync(id);
  } catch { // swallowed
    seen.push(id);
  }
}

export function tellsDone(id: string): void {
  try {
    sync(id);
  } catch { // swallowed
    listeners.onDone(id);
  }
}

function mention(id: string): void {
  logger.warn(`sync of ${id} failed`);
}
