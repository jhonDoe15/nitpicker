import { connect } from 'node:net';
import { afterEach, expect, it } from 'vitest';
import { TYPED_SERVER_VARIABLE, type TypedServer, startTypedServer } from './typed-server.mts';

const servers: TypedServer[] = [];

const STALE_ENGINE = [
  "const { createInterface } = require('node:readline');",
  "createInterface({ input: process.stdin }).on('line', (line) => {",
  '  const { id } = JSON.parse(line);',
  "  process.on('SIGTERM', () => {",
  "    process.stdout.write(JSON.stringify({ status: 0, stderr: 'late', id }) + '\\n', () => process.exit(0));",
  '  });',
  "  process.stdout.write('noise\\n');",
  '});',
].join('\n');

afterEach(async () => {
  for (const server of servers.splice(0)) {
    await server.close();
  }
});

function answerTo(address: string): Promise<string> {
  return new Promise((resolve) => {
    const socket = connect(address);
    let text = '';
    socket.setEncoding('utf8');
    socket.on('data', (chunk: string) => {
      text += chunk;
    });
    socket.on('close', () => {
      resolve(text);
    });
    socket.on('error', () => undefined);
    socket.write(`${JSON.stringify({ args: ['noise'] })}\n`);
  });
}

it('ignores what an engine writes after it was stopped for a line that is not an answer', async () => {
  const server = await startTypedServer(
    {},
    { binary: process.execPath, arguments: ['-e', STALE_ENGINE] },
  );
  servers.push(server);
  const address = server.environment[TYPED_SERVER_VARIABLE] ?? '';

  expect(await answerTo(address)).toBe('');
});
