import { afterEach, expect, it } from 'vitest';
import { exchange, NO_ANSWER } from './test-support/exchange.mts';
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

it('ignores what an engine writes after it was stopped for a line that is not an answer', async () => {
  const server = await startTypedServer(
    {},
    { binary: process.execPath, arguments: ['-e', STALE_ENGINE] },
  );
  servers.push(server);
  const address = server.environment[TYPED_SERVER_VARIABLE] ?? '';

  const answer = await exchange(address, (socket) => {
    socket.write(`${JSON.stringify({ args: ['noise'] })}\n`);
  });

  expect(answer).toEqual(NO_ANSWER);
});
