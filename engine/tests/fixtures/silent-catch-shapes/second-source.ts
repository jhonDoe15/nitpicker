declare function fromNetwork(id: string): Promise<string>;
declare function getOrdersFromDatabase(id: string): Promise<string>;
declare function loadFromReplica(id: string): Promise<string>;
declare const logger: { error(...parts: unknown[]): void };
declare const socket: { close(code?: number, reason?: string): void };
declare const request: { abort(): void };
declare const signal: { throwIfAborted(): void };
declare const cache: { get(id: string): string; getDefault(): string; getStale(id: string): string };
declare function assertNever(value: never): never;
declare function run(id: string): void;

export async function returnsAGetter(id: string): Promise<string> {
  try {
    return await fromNetwork(id);
  } catch {
    return getOrdersFromDatabase(id);
  }
}

export async function awaitsAGetter(id: string): Promise<string> {
  try {
    return await fromNetwork(id);
  } catch {
    return await getOrdersFromDatabase(id);
  }
}

export async function awaitsIntoALocal(id: string): Promise<string> {
  try {
    return await fromNetwork(id);
  } catch {
    const order = await loadFromReplica(id);
    return order;
  }
}

export function returnsAGetterWithAKey(id: string): string {
  try {
    return load(id);
  } catch {
    return cache.getStale(id);
  }
}

export function closesWithAReason(id: string): void {
  try {
    run(id);
  } catch (error) {
    logger.error(error);
    socket.close(1011, 'bad message');
  }
}

export function aborts(id: string): void {
  try {
    run(id);
  } catch {
    request.abort();
  }
}

export function checksTheSignal(event: never): void {
  try {
    run('a');
  } catch (error) { // swallowed
    signal.throwIfAborted();
    logger.error(error);
  }
}

export function assertsNever(event: never): void {
  try {
    run('a');
  } catch {
    return assertNever(event);
  }
}

export function readsAConstant(id: string): string {
  try {
    return load(id);
  } catch { // swallowed
    return getFallbackName();
  }
}

export function readsAField(id: string): string {
  try {
    return load(id);
  } catch { // swallowed
    return cache.getDefault();
  }
}

export class Named {
  private readonly name = 'none';

  title(id: string): string {
    try {
      return load(id);
    } catch { // swallowed
      return this.getName();
    }
  }

  private getName(): string {
    return this.name;
  }
}

export function closesItself(id: string): void {
  try {
    run(id);
  } catch { // swallowed
    socket.close();
  }
}

export function discardsAGetter(id: string): void {
  try {
    run(id);
  } catch { // swallowed
    getFallbackName();
  }
}

export async function keepsAConstantInALocal(id: string): Promise<string> {
  try {
    return await fromNetwork(id);
  } catch { // swallowed
    const name = getFallbackName();
    return name;
  }
}

function getFallbackName(): string {
  return 'none';
}

function load(id: string): string {
  run(id);
  return id;
}

const getNone = () => 'none';

export function readsAnArrowConstant(id: string): string {
  try {
    return load(id);
  } catch { // swallowed
    return getNone();
  }
}

export async function returnsALocalSetLater(id: string): Promise<string | undefined> {
  try {
    return await fromNetwork(id);
  } catch { // swallowed
    let order: string | undefined;
    return order;
  }
}

declare const fs: { close(descriptor: number): void };
declare const IO: { close(target: unknown): void };

export function closesADescriptor(descriptor: number): void {
  try {
    run('a');
  } catch (error) { // swallowed
    logger.error(error);
    fs.close(descriptor);
  }
}

export function closesWithAHelper(): void {
  try {
    run('a');
  } catch (error) { // swallowed
    logger.error(error);
    IO.close(socket);
  }
}
