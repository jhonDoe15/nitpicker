declare const channel: { close(): void };
declare const logger: { warn(...parts: unknown[]): void };
declare const response: { status(code: number): { json(body: unknown): void }; sendStatus(code: number): void };
declare function send(): Promise<string>;
declare function reject(reason: Error): void;
declare function fail(reason: string): string;
declare class SendError extends Error {}

export function rejects(message: string): Promise<never> {
  try {
    channel.close();
  } catch {}
  return Promise.reject(new Error(message));
}

export function throws(message: string): never {
  try {
    channel.close();
  } catch (error) {
    logger.warn('close failed', error);
  }
  throw new Error(message);
}

export async function lastResort(): Promise<string> {
  try {
    return await send();
  } catch {}
  return fail('unreachable host');
}

export async function namedError(): Promise<string | SendError> {
  try {
    return await send();
  } catch {}
  return new SendError();
}

export async function failedResult(): Promise<unknown> {
  try {
    return await send();
  } catch {}
  return { ok: false };
}

export function callsReject(): void {
  try {
    channel.close();
  } catch {}
  reject(new Error('closed'));
}

export function answersError(): void {
  try {
    channel.close();
  } catch {}
  response.status(500).json({});
}

export function answersSuccess(): void {
  try {
    channel.close();
  } catch {} // swallowed
  response.sendStatus(204);
}

export async function fallsBack(): Promise<string | null> {
  try {
    return await send();
  } catch {} // swallowed
  return null;
}

export function resolves(): Promise<void> {
  try {
    channel.close();
  } catch {} // swallowed
  return Promise.resolve();
}

export function failsLater(): never {
  try {
    channel.close();
  } catch {} // swallowed
  logger.warn('closing');
  throw new Error('closed');
}

export function failsSometimes(open: boolean): void {
  try {
    channel.close();
  } catch {} // swallowed
  if (open) {
    throw new Error('still open');
  }
}

export function doesWork(): never {
  try {
    channel.close();
  } catch { // swallowed
    channel.close();
  }
  throw new Error('closed');
}

export function innerOnly(open: boolean): void {
  if (open) {
    try {
      channel.close();
    } catch {} // swallowed
  }
  throw new Error('closed');
}

export async function awaitsRejection(): Promise<never> {
  try {
    channel.close();
  } catch (error) {
    logger?.warn(error);
    void logger.warn(error);
  }
  return await Promise.reject(new Error('closed'));
}

export async function awaitedStatement(): Promise<void> {
  try {
    channel.close();
  } catch {}
  await Promise.reject(new Error('closed'));
}

export function exits(): void {
  try {
    channel.close();
  } catch {}
  process.exit(-1);
}

export function exitsCleanly(): void {
  try {
    channel.close();
  } catch {} // swallowed
  process.exit(0);
}

export function optionalStatus(): void {
  try {
    channel.close();
  } catch {}
  response?.status(503);
}

export async function carriesError(cause: Error): Promise<unknown> {
  try {
    return await send();
  } catch {}
  return { data: null, error: cause };
}

export async function successShape(data: string[]): Promise<unknown> {
  try {
    data.push(await send());
  } catch {} // swallowed
  return { data, error: null };
}

export async function successWithReason(): Promise<unknown> {
  try {
    await send();
  } catch {} // swallowed
  return { reason: 'completed', ok: true, error: undefined };
}

export function returnsALog(): unknown {
  try {
    channel.close();
  } catch {} // swallowed
  return console.error('closed');
}

export function finallyWins(): number {
  try {
    channel.close();
  } catch {} finally { // swallowed
    logger.warn('done');
  }
  throw new Error('closed');
}

export function returnsNothing(): void {
  try {
    channel.close();
  } catch {} // swallowed
  return;
}

export function inACase(kind: string): void {
  switch (kind) {
    case 'close':
      try {
        channel.close();
      } catch {}
      throw new Error('closed');
    default:
      try {
        channel.close();
      } catch {} // swallowed
  }
}

export function lastInTheFunction(): void {
  try {
    channel.close();
  } catch {} // swallowed
}

export function throwsWithoutBraces(open: boolean): void {
  if (open)
    try {
      channel.close();
    } catch {} // swallowed
  throw new Error('closed');
}

export function answersByName(): unknown {
  try {
    channel.close();
  } catch {}
  return new RangeError('closed');
}

export function makesSomething(): unknown {
  try {
    channel.close();
  } catch {} // swallowed
  return new Map();
}

export function plainCall(): void {
  try {
    channel.close();
  } catch {} // swallowed
  send();
}

export function setsUpFirst(): void {
  try {
    channel.close();
  } catch { // swallowed
    const reason = 'closed';
  }
  throw new Error('closed');
}

export function unknownStatus(code: number): void {
  try {
    channel.close();
  } catch {} // swallowed
  response.status(code);
}

export function spreadResult(rest: object): unknown {
  try {
    channel.close();
  } catch {}
  return { ...rest, ok: false };
}
