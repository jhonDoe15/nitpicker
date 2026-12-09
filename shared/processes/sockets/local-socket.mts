import { mkdtemp } from 'node:fs/promises';
import type { Server } from 'node:net';
import { tmpdir } from 'node:os';
import path from 'node:path';

export type LocalSocket = { readonly address: string; readonly folder?: string };

/** A socket path private to this process: a named pipe on Windows, else a socket file in a new temp folder. */
export async function localSocket(pipeName: string, folderName: string): Promise<LocalSocket> {
  if (process.platform === 'win32') {
    const pipe = `nitpicker-${pipeName}-${String(process.pid)}-${String(Date.now())}`;
    return { address: path.join('\\\\?\\pipe', pipe) };
  }
  const folder = await mkdtemp(path.join(tmpdir(), `nitpicker-${folderName}-`));
  return { address: path.join(folder, 's'), folder };
}

export function listening(server: Server, address: string): Promise<void> {
  return new Promise((resolve, reject) => {
    server.once('error', reject);
    server.listen(address, () => {
      server.off('error', reject);
      resolve();
    });
  });
}
