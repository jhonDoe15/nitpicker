import { readSync } from 'node:fs';

const CHUNK_BYTES = 1024 * 1024;

export function byteChunks(descriptor: number): Iterable<Buffer> {
  const buffer = Buffer.alloc(CHUNK_BYTES);
  const reached = { position: 0 };
  return {
    [Symbol.iterator]: () => ({
      next: (): IteratorResult<Buffer> => {
        const read = readSync(descriptor, buffer, 0, buffer.length, reached.position);
        reached.position += read;
        return read > 0
          ? { done: false, value: buffer.subarray(0, read) }
          : { done: true, value: undefined };
      },
    }),
  };
}
