import { type Socket, createConnection } from 'node:net';

function flushed(socket: Socket, chunk: string): Promise<void> {
  return new Promise((resolve) => {
    socket.write(chunk, () => {
      resolve();
    });
  });
}

async function writeInPieces(socket: Socket, chunks: readonly string[]): Promise<void> {
  for (const chunk of chunks) {
    await flushed(socket, chunk);
  }
}

export function exchange(address: string, chunks: readonly string[]): Promise<string> {
  return new Promise<string>((resolve, reject) => {
    const received: string[] = [];
    const socket = createConnection(address);
    socket.setEncoding('utf8');
    socket.on('data', (chunk: string) => received.push(chunk));
    socket.on('error', reject);
    socket.on('close', () => {
      resolve(received.join(''));
    });
    socket.on('connect', () => {
      void writeInPieces(socket, chunks);
    });
  });
}
