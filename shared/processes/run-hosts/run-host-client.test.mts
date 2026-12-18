import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { createServer, type Server } from 'node:net';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { fieldOf, parseJson, textOf } from '../../values/readers.mts';
import { RUN_HOSTS_VARIABLE, runOnRunHost } from './run-host-client.mts';

type Behavior = { reply: string; prepare: (stdoutFile: string) => void };

let behavior: Behavior;
let server: Server;
let folder: string;
let address: string;

beforeAll(async () => {
  folder = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-host-client-')));
  address = path.join(folder, 'host.sock');
  server = createServer((socket) => {
    socket.setEncoding('utf8');
    socket.once('data', (line: string) => {
      behavior.prepare(textOf(fieldOf(parseJson(line.trim()), 'stdoutFile')));
      socket.end(`${behavior.reply}\n`);
    });
  });
  await new Promise<void>((resolve) => server.listen(address, resolve));
});

afterAll(async () => {
  await new Promise((resolve) => server.close(resolve));
  rmSync(folder, { recursive: true, force: true });
});

function answering(reply: string, prepare: (stdoutFile: string) => void = () => undefined): string {
  behavior = { reply, prepare };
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
    [
      'a signal that ended the host',
      '{"signal":"SIGKILL","stderr":"killed"}',
      { status: undefined, signal: 'SIGKILL', stderr: 'killed', stdout: '' },
    ],
    [
      'a signal that is not a signal name',
      '{"status":1,"signal":"killed","stderr":""}',
      { status: 1, signal: undefined, stderr: '', stdout: '' },
    ],
    [
      'a signal that is not text',
      '{"status":1,"signal":9,"stderr":""}',
      { status: 1, signal: undefined, stderr: '', stdout: '' },
    ],
  ])('reads %s', async (_name, reply, expected) => {
    expect(await run(answering(reply))).toEqual(expected);
  });

  it.each([
    ['an unreadable reply', 'not json'],
    ['a status that is not a number', '{"status":"zero"}'],
  ])('leaves the work to the caller after %s', async (_name, reply) => {
    expect(await run(answering(reply))).toBeUndefined();
  });

  it('reads the output the host wrote', async () => {
    const address = answering('{"status":0,"stderr":""}', (file) => {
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
    expect(await run(answering('{"status":0,"stderr":""}'))).toEqual({
      status: 0,
      signal: undefined,
      stderr: '',
      stdout: '',
    });
  });

  it('fails when the output cannot be read', async () => {
    const address = answering('{"status":0}', (file) => {
      mkdirSync(file);
    });

    await expect(run(address)).rejects.toThrow(/^could not read the hosted task's output /u);
  });
});
