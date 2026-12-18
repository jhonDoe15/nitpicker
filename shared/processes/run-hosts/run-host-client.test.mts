import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { createServer, type Server } from 'node:net';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { fieldOf, parseJson, textOf } from '../../values/readers.mts';
import { RUN_HOSTS_VARIABLE, runOnRunHost } from './run-host-client.mts';

const servers: Server[] = [];
const folders: string[] = [];

afterEach(() => {
  for (const server of servers.splice(0)) {
    server.close();
  }
  for (const folder of folders.splice(0)) {
    rmSync(folder, { recursive: true, force: true });
  }
});

async function answering(
  reply: string,
  prepare: (stdoutFile: string) => void = () => undefined,
): Promise<string> {
  const folder = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-host-client-')));
  folders.push(folder);
  const address = path.join(folder, 'host.sock');
  const server = createServer((socket) => {
    socket.setEncoding('utf8');
    socket.once('data', (line: string) => {
      prepare(textOf(fieldOf(parseJson(line.trim()), 'stdoutFile')));
      socket.end(`${reply}\n`);
    });
  });
  servers.push(server);
  await new Promise<void>((resolve) => server.listen(address, resolve));
  return address;
}

async function run(address: string) {
  return runOnRunHost({
    script: '/hosted.mjs',
    args: [],
    cwd: '/work',
    env: { [RUN_HOSTS_VARIABLE]: address },
    timeoutMs: 5_000,
  });
}

describe('runOnRunHost replies', () => {
  it.each([
    ['a signal that ended the host', '{"signal":"SIGKILL","stderr":"killed"}', 'SIGKILL'],
    ['a signal that is not a signal name', '{"status":1,"signal":"killed"}', undefined],
    ['a signal that is not text', '{"status":1,"signal":9}', undefined],
  ])('reads %s', async (_name, reply, signal) => {
    expect(await run(await answering(reply))).toMatchObject({ signal });
  });

  it.each([
    ['an unreadable reply', 'not json'],
    ['a status that is not a number', '{"status":"zero"}'],
  ])('leaves the work to the caller after %s', async (_name, reply) => {
    expect(await run(await answering(reply))).toBeUndefined();
  });

  it('reads the output the host wrote', async () => {
    const address = await answering('{"status":0,"stderr":""}', (file) => {
      writeFileSync(file, 'hosted output');
    });

    expect(await run(address)).toEqual({
      status: 0,
      signal: undefined,
      stderr: '',
      stdout: 'hosted output',
    });
  });

  it('reads no output from a host that wrote none', async () => {
    expect(await run(await answering('{"status":0}'))).toMatchObject({ stdout: '' });
  });

  it('fails when the output cannot be read', async () => {
    const address = await answering('{"status":0}', (file) => {
      mkdirSync(file);
    });

    await expect(run(address)).rejects.toThrow(/^could not read the hosted task's output /u);
  });
});
