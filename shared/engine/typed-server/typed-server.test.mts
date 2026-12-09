import { connect } from 'node:net';
import { afterEach, describe, expect, it } from 'vitest';
import { fieldOf, parseJson, textOf } from '../../values/readers.mts';
import { sharedCompilerLimitMegabytes } from '../../processes/memory/node-heap.mts';
import { TYPED_SERVER_VARIABLE, type TypedServer, startTypedServer } from './typed-server.mts';

const servers: TypedServer[] = [];

const FAKE_ENGINE = [
  "const { createInterface } = require('node:readline');",
  'let busy = false;',
  'let idles = 0;',
  "createInterface({ input: process.stdin }).on('line', (line) => {",
  '  const { args, idle } = JSON.parse(line);',
  '  if (idle === true) { idles += 1; return; }',
  "  if (args[0] === 'idles') {",
  "    const stderr = idles + ' pid ' + process.pid;",
  "    process.stdout.write(JSON.stringify({ status: 0, stderr }) + '\\n');",
  '    return;',
  '  }',
  "  if (args[0] === 'crash') process.exit(9);",
  "  if (args[0] === 'hang') return;",
  "  if (args[0] === 'limit') {",
  '    const stderr = String(process.env.GOMEMLIMIT);',
  "    process.stdout.write(JSON.stringify({ status: 0, stderr }) + '\\n');",
  '    return;',
  '  }',
  "  if (args[0] === 'noise') { process.stdout.write('noise\\n'); return; }",
  '  const overlapping = busy;',
  '  busy = true;',
  '  setTimeout(() => {',
  '    busy = false;',
  "    const stderr = args[0] + ' pid ' + process.pid + (overlapping ? ' overlapping' : '');",
  "    process.stdout.write(JSON.stringify({ status: 0, stderr }) + '\\n');",
  '  }, 20);',
  '});',
].join('\n');

type Started = {
  readonly limitMs?: number;
  readonly idleMs?: number;
  readonly memoryMegabytes?: number;
  readonly environment?: Record<string, string>;
};

async function started({ environment = {}, ...options }: Started = {}): Promise<string> {
  const server = await startTypedServer(environment, {
    binary: process.execPath,
    arguments: ['-e', FAKE_ENGINE],
    ...options,
  });
  servers.push(server);
  const address = server.environment[TYPED_SERVER_VARIABLE];
  if (address === undefined) {
    throw new Error('no typed server');
  }
  return address;
}

type Answer = { readonly status: number; readonly stderr: string };

const NO_ANSWER: Answer = { status: -1, stderr: 'no answer' };

function answerOf(value: unknown): Answer {
  return { status: Number(fieldOf(value, 'status')), stderr: textOf(fieldOf(value, 'stderr')) };
}

function call(address: string, first: string): Promise<Answer> {
  return new Promise((resolve) => {
    const socket = connect(address);
    let text = '';
    socket.setEncoding('utf8');
    socket.on('data', (chunk: string) => {
      text += chunk;
    });
    socket.on('close', () => {
      resolve(text === '' ? NO_ANSWER : answerOf(parseJson(text)));
    });
    socket.on('error', () => undefined);
    socket.write(`${JSON.stringify({ args: [first] })}\n`);
  });
}

function settle(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 100));
}

function pidOf(answer: Answer): string {
  return answer.stderr.split(' pid ')[1] ?? '';
}

afterEach(async () => {
  const closed = await Promise.allSettled(servers.splice(0).map((server) => server.close()));
  const failure = closed.find((result) => result.status === 'rejected');
  if (failure !== undefined) {
    throw new Error('A typed server did not close', { cause: failure.reason });
  }
});

describe('typed server', () => {
  it('answers every call on one engine, one call at a time', async () => {
    const address = await started();
    const answers = await Promise.all(['a', 'b', 'c'].map((name) => call(address, name)));
    expect(answers.map(({ status }) => status)).toEqual([0, 0, 0]);
    expect(answers.map(({ stderr }) => stderr.split(' ')[0])).toEqual(['a', 'b', 'c']);
    expect(answers.some(({ stderr }) => stderr.includes('overlapping'))).toBe(false);
    expect(new Set(answers.map(pidOf)).size).toBe(1);
  });

  it('tells an idle engine to free memory once per quiet spell, and keeps it', async () => {
    const address = await started({ idleMs: 20 });
    const first = await call(address, 'a');
    await settle();
    await settle();
    const counted = await call(address, 'idles');
    expect(counted.stderr.split(' ')[0]).toBe('1');
    expect(pidOf(counted)).toBe(pidOf(first));
  });

  it('does not tell a busy engine that it is idle', async () => {
    const address = await started({ idleMs: 2000 });
    await Promise.all(['a', 'b', 'c', 'd'].map((name) => call(address, name)));
    const counted = await call(address, 'idles');
    expect(counted.stderr.split(' ')[0]).toBe('0');
  });

  it('gives the compiler a soft memory limit unless one is set', async () => {
    const limited = await started({ memoryMegabytes: 2560 });
    expect((await call(limited, 'limit')).stderr).toBe('2560MiB');
    const chosen = await started({ memoryMegabytes: 2560, environment: { GOMEMLIMIT: '4GiB' } });
    expect((await call(chosen, 'limit')).stderr).toBe('4GiB');
  });

  it('sizes the compiler limit from machine memory, 2 GiB at least', () => {
    expect(sharedCompilerLimitMegabytes(15 * 1024 ** 3)).toBe(2560);
    expect(sharedCompilerLimitMegabytes(8 * 1024 ** 3)).toBe(2048);
  });

  it('leaves a call unanswered when the engine stops, so it runs alone, and starts a new engine', async () => {
    const address = await started();
    const before = await call(address, 'a');
    const crashed = call(address, 'crash');
    await settle();
    const after = call(address, 'b');
    expect(await crashed).toEqual(NO_ANSWER);
    expect((await after).status).toBe(0);
    expect(pidOf(await after)).not.toBe(pidOf(before));
  });

  it('stops the engine of a call whose caller went away', async () => {
    const address = await started();
    const before = await call(address, 'a');
    const socket = connect(address);
    socket.on('error', () => undefined);
    socket.write(`${JSON.stringify({ args: ['hang'] })}\n`);
    await settle();
    socket.destroy();
    await settle();
    const after = await call(address, 'b');
    expect(after.status).toBe(0);
    expect(pidOf(after)).not.toBe(pidOf(before));
  });

  it('closes while a call runs without waiting for it', async () => {
    const address = await started();
    const hung = call(address, 'hang');
    await settle();
    await servers.splice(0).at(0)?.close();
    expect(await hung).toEqual(NO_ANSWER);
  });

  it('stops a call that takes longer than the limit', async () => {
    const address = await started({ limitMs: 200 });
    const hung = call(address, 'hang');
    await settle();
    const after = await call(address, 'b');
    expect(await hung).toEqual({
      status: 1,
      stderr: 'the typed checks took longer than 0.2 seconds',
    });
    expect(after.status).toBe(0);
  });

  it('leaves a call unanswered when the engine writes something that is not an answer', async () => {
    const address = await started();
    expect(await call(address, 'noise')).toEqual(NO_ANSWER);
    expect((await call(address, 'b')).status).toBe(0);
  });

  it('is not started without an engine or when switched off', async () => {
    const off = await startTypedServer({ [TYPED_SERVER_VARIABLE]: 'off' }, { binary: 'engine' });
    const missing = await startTypedServer({ NITPICKER_ENGINE: 'off' });
    expect(off.environment).toEqual({});
    expect(missing.environment).toEqual({});
  });
});
