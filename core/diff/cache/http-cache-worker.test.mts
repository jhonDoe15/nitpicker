import { createServer } from 'node:http';
import { once } from 'node:events';
import { fileURLToPath } from 'node:url';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { fieldOf } from '../../../shared/values/readers.mts';

const WORKER = fileURLToPath(new URL('./http-cache-worker.mts', import.meta.url));

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

async function exitCodesFor(status: number): Promise<unknown[]> {
  const server = createServer((_request, response) => {
    response.writeHead(status).end('stored');
  });
  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  const url = `http://127.0.0.1:${String(fieldOf(server.address(), 'port'))}/entry`;
  const codes: unknown[] = [];
  const exit = (code: unknown) => codes.push(code);
  vi.spyOn(process.stdout, 'write').mockReturnValue(true);
  vi.stubGlobal(
    'process',
    Object.create(process, {
      argv: { value: [process.execPath, WORKER, 'GET', url, '5000'] },
      exit: { value: exit },
    }),
  );
  vi.resetModules();
  try {
    await import('./http-cache-worker.mts');
    return codes;
  } finally {
    server.close();
  }
}

describe('the cache request worker', () => {
  it('exits by itself after a request that worked', async () => {
    await expect(exitCodesFor(200)).resolves.toEqual([]);
  });

  it('exits with the code of a missing entry', async () => {
    await expect(exitCodesFor(404)).resolves.toEqual([3]);
  });
});
