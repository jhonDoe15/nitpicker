interface Readable {
  on(event: 'data', listener: (chunk: any) => void): this;
  on(event: 'end', listener: () => void): this;
  [Symbol.asyncIterator](): AsyncIterableIterator<any>;
}
interface Socket {
  on(event: 'data', listener: (chunk: Buffer) => void): this;
  on(event: 'end', listener: () => void): this;
}
interface Buffer extends Uint8Array {
  toString(charset?: string): string;
  includes(value: string): boolean;
}
declare const child: { stdout: Readable; stderr: Readable };
declare const socket: Socket;
declare const frames: AsyncIterable<Uint8Array>;
declare const messages: AsyncIterable<string>;
declare const READY: string;
declare const Readable: { from(items: unknown): Readable };
declare const other: { on(event: string, listener: (chunk: any) => void): void };
declare function done(): void;

export function handlers(state: { out: string }) {
  let out = '';
  let maybe: string | undefined = '';
  let loose: string | number = '';
  child.stdout.on('data', function collect(chunk) {
    out += chunk;
  });
  child.stdout.on('data', function collect() {
    out += collect;
  });
  child.stdout.on('data', (chunk) => {
    maybe! += chunk;
    maybe = maybe! + chunk;
    (loose as string) += chunk;
    out = out + chunk;
    out = out + chunk.toString();
    state.out = state.out + chunk;
  });
  child.stderr.on('data', (chunk) => {
    out = chunk + out;
    out = state.out + chunk;
    out -= chunk;
    out += out + chunk;
    const next = out + chunk;
    let local = '';
    local = local + chunk;
    done();
  });
  return [out, maybe, loose];
}

export async function loops(any: any, untyped: any) {
  let out = '';
  let chunk;
  let typed: Buffer;
  const stream = messages;
  for await (chunk of child.stdout) out += chunk;
  out += chunk;
  for await (typed of any) out += typed;
  const { stdout } = untyped;
  for await (chunk of stdout) out += chunk;
  for await (chunk of messages) out += chunk;
  for await (chunk of stream) out += chunk;
  for await (chunk of child.stdout) {
    chunk = String(chunk);
    out += chunk;
  }
  for await (chunk of child.stderr) done();
  for (chunk of [READY]) out += chunk;
  return out;
}
