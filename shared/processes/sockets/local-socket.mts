import { mkdtemp, rm } from 'node:fs/promises';
import type { Server, Socket } from 'node:net';
import { tmpdir } from 'node:os';
import path from 'node:path';

export type LocalSocket = { readonly address: string; readonly folder?: string };

export type SocketNames = { readonly pipe: string; readonly folder: string };

/** A socket path private to this process: a named pipe on Windows, else a socket file in a new temp folder. */
async function localSocket(names: SocketNames): Promise<LocalSocket> {
  if (process.platform === 'win32') {
    const pipe = `nitpicker-${names.pipe}-${String(process.pid)}-${String(Date.now())}`;
    return { address: path.join('\\\\?\\pipe', pipe) };
  }
  const folder = await mkdtemp(path.join(tmpdir(), `nitpicker-${names.folder}-`));
  return { address: path.join(folder, 's'), folder };
}

function listening(server: Server, address: string): Promise<void> {
  return new Promise((resolve, reject) => {
    server.once('error', reject);
    server.listen(address, () => {
      server.off('error', reject);
      resolve();
    });
  });
}

export async function removeSocketFolder(folder: string | undefined): Promise<void> {
  if (folder !== undefined) {
    await rm(folder, { recursive: true, force: true });
  }
}

async function chosenSocket(
  names: SocketNames,
): Promise<LocalSocket | { readonly failed: string }> {
  try {
    return await localSocket(names);
  } catch (error) {
    return { failed: String(error) };
  }
}

/** Has the server listen on a new local socket, or says why it could not, leaving no socket folder behind. */
export async function boundSocket(
  server: Server,
  names: SocketNames,
): Promise<LocalSocket | { readonly failed: string }> {
  const chosen = await chosenSocket(names);
  if ('failed' in chosen) {
    return chosen;
  }
  try {
    await listening(server, chosen.address);
    return chosen;
  } catch (error) {
    await removeSocketFolder(chosen.folder);
    return { failed: String(error) };
  }
}

export function closeServer(server: Server, sockets: ReadonlySet<Socket>): Promise<void> {
  for (const socket of sockets) {
    socket.destroy();
  }
  return new Promise<void>((resolve, reject) => {
    server.close((error) => {
      if (error === undefined) {
        resolve();
      } else {
        reject(error);
      }
    });
  });
}
