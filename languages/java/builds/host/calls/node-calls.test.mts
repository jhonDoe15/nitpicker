import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { PassThrough, Writable } from 'node:stream';
import { pathToFileURL } from 'node:url';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { withEnvironment, withStderr, type EnvironmentChange } from './call-scope.mts';
import { doneMarker } from './call-protocol.mts';
import { type CallHost, type CallRequest, requestOf, runCall, serveCalls } from './node-calls.mts';

const TARGETS = pathToFileURL(path.join(import.meta.dirname, 'test-support/call-targets.mts')).href;
const NODE_CALLS = path.join(import.meta.dirname, 'node-calls.mts');
const TARGET_URL = 'file:///targets.mjs';
const roots: string[] = [];
const saved: [string, PropertyDescriptor][] = [];
const listeners = process.listeners('unhandledRejection');

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
  for (const listener of process.listeners('unhandledRejection')) {
    if (!listeners.includes(listener)) {
      process.off('unhandledRejection', listener);
    }
  }
  process.exitCode = undefined;
  for (const [name, descriptor] of saved.splice(0)) {
    Object.defineProperty(process, name, descriptor);
  }
  vi.unstubAllEnvs();
  vi.restoreAllMocks();
  vi.resetModules();
});

function replaceStream(name: 'stdin' | 'stdout', stream: PassThrough | Writable): void {
  const original = Object.getOwnPropertyDescriptor(process, name);
  if (original !== undefined) {
    saved.push([name, original]);
  }
  Object.defineProperty(process, name, { value: stream, configurable: true });
}

function line(fields: Record<string, unknown>): string {
  return JSON.stringify({
    id: 'call-1',
    url: TARGET_URL,
    name: 'main',
    arguments: [],
    ...fields,
  });
}

function collector(): { readonly stream: Writable; readonly chunks: string[] } {
  const chunks: string[] = [];
  const stream = new Writable({
    write(chunk, _encoding, done) {
      chunks.push(String(chunk));
      done();
    },
  });
  return { stream, chunks };
}

function hostOf(env: NodeJS.ProcessEnv = {}): { host: CallHost; chunks: string[] } {
  const { stream, chunks } = collector();
  return { host: { env, stderr: stream }, chunks };
}

function call(
  name: string,
  args: readonly unknown[],
  more: Partial<CallRequest> = {},
): CallRequest {
  return {
    id: 'call-1',
    url: TARGETS,
    name,
    arguments: args,
    environment: {},
    unset: [],
    replaceEnvironment: false,
    ...more,
  };
}

function change(more: Partial<EnvironmentChange>): EnvironmentChange {
  return { environment: {}, unset: [], replaceEnvironment: false, ...more };
}

describe('requestOf', () => {
  it('removes the variables the request sets to null and the ones it lists as unset', () => {
    const request = requestOf(
      line({
        environment: { KEPT: 'value', DROPPED: null },
        unset: ['LISTED'],
        replaceEnvironment: false,
      }),
    );

    expect(request).toEqual({
      id: 'call-1',
      url: TARGET_URL,
      name: 'main',
      arguments: [],
      environment: { KEPT: 'value' },
      unset: ['LISTED', 'DROPPED'],
      replaceEnvironment: false,
    });
  });

  it('reads the arguments, the stderr file and the replace flag, and defaults what is missing', () => {
    const full = requestOf(
      line({ arguments: [1, 'two'], stderr: '/tmp/call.log', replaceEnvironment: true }),
    );
    const bare = requestOf(JSON.stringify({ id: 'bare', arguments: 'no list' }));

    expect(full).toEqual({
      id: 'call-1',
      url: TARGET_URL,
      name: 'main',
      arguments: [1, 'two'],
      environment: {},
      unset: [],
      replaceEnvironment: true,
      stderr: '/tmp/call.log',
    });
    expect(bare).toEqual({
      id: 'bare',
      url: 'undefined',
      name: 'undefined',
      arguments: [],
      environment: {},
      unset: [],
      replaceEnvironment: false,
    });
  });
});

describe('runCall', () => {
  it('returns the value of the call, its exit code and what it wrote to stderr', async () => {
    const { host } = hostOf();

    const valued = await runCall(call('later', [4]), host);
    const coded = await runCall(call('exitCode', [3]), host);
    const logged = await runCall(call('logged', ['text\n']), { env: {}, stderr: process.stderr });

    expect(valued).toEqual({ status: 0, value: 8, stderr: '' });
    expect(coded).toEqual({ status: 3, value: undefined, stderr: '' });
    expect(logged).toEqual({ status: 0, value: undefined, stderr: 'text\nconsole line\n' });
  });

  it('fails with the stack of a thrown error and the text of anything else', async () => {
    const { host } = hostOf();

    const error = await runCall(call('failing', ['no plan']), host);
    const text = await runCall(call('rejecting', []), host);
    const stackless = await runCall(call('stackless', []), host);
    const missing = await runCall(call('missing', []), host);

    expect([error.status, error.message, error.stderr.split('\n')[0]]).toEqual([
      1,
      'no plan',
      'Error: no plan',
    ]);
    expect(text).toEqual({ status: 1, message: 'plain text', stderr: 'plain text\n' });
    expect(stackless).toEqual({ status: 1, message: 'no stack', stderr: 'no stack\n' });
    expect(missing.message).toBe(`${TARGETS} has no function missing`);
  });

  it('fails a call whose stderr file cannot be opened and writes the failure to the host', async () => {
    const { host, chunks } = hostOf();
    const file = '/nonexistent/folder/call.log';

    const reply = await runCall(call('logged', ['text'], { stderr: file }), host);

    const message = `ENOENT: no such file or directory, open '${file}'`;
    expect(reply).toEqual({ status: 1, message, stderr: '' });
    expect(chunks.join('').split('\n')[0]).toBe(`Error: ${message}`);
  });

  it('puts the environment the call changed back', async () => {
    vi.stubEnv('NITPICKER_SCOPE_KEPT', 'old');
    vi.stubEnv('NITPICKER_SCOPE_OTHER', 'other');
    const host = { env: process.env, stderr: collector().stream };

    const reply = await runCall(
      call('environmentValue', ['NITPICKER_SCOPE_KEPT'], {
        environment: { NITPICKER_SCOPE_KEPT: 'new' },
        unset: ['NITPICKER_SCOPE_OTHER'],
      }),
      host,
    );

    expect(reply.value).toBe('new');
    expect([process.env['NITPICKER_SCOPE_KEPT'], process.env['NITPICKER_SCOPE_OTHER']]).toEqual([
      'old',
      'other',
    ]);
  });
});

describe('withEnvironment', () => {
  it('drops every other variable when the environment is replaced, and brings them back', () => {
    const target: NodeJS.ProcessEnv = { A: '1', B: '2' };

    const restore = withEnvironment(
      target,
      change({ environment: { B: '3', C: '4' }, replaceEnvironment: true }),
    );
    const during = { ...target };
    restore();

    expect(during).toEqual({ B: '3', C: '4' });
    expect(target).toEqual({ A: '1', B: '2' });
  });
});

describe('withStderr', () => {
  it('keeps text, buffers and other values, and calls the callback of a write', async () => {
    const stream = new PassThrough();
    const done = vi.fn();

    const scope = withStderr(stream, undefined);
    stream.write('text ');
    stream.write(Buffer.from('bytes '), done);
    stream.write(7, 'utf8', done);
    await Promise.resolve();
    const text = scope.text();
    scope.restore();

    expect(text).toBe('text bytes 7');
    expect(done).toHaveBeenCalledTimes(2);
    expect(Object.getOwnPropertyDescriptor(stream, 'write')).toBeUndefined();
  });

  it('writes to a file and puts back a write function the stream had of its own', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-scope-'));
    roots.push(root);
    const file = path.join(root, 'stderr.log');
    const original = vi.fn((_chunk: unknown) => true);
    const stream = { write: original };

    const scope = withStderr(stream, file);
    stream.write('filed');
    scope.restore();

    expect(readFileSync(file, 'utf8')).toBe('filed');
    expect(scope.text()).toBe('');
    expect(stream.write).toBe(original);
    expect(original).toHaveBeenCalledTimes(0);
  });
});

describe('serveCalls', () => {
  it('tags the failure reply of a request it cannot read with the id the line carries', async () => {
    const { host } = hostOf();
    const input = new PassThrough();
    const output = new PassThrough();
    const replies: string[] = [];
    output.on('data', (chunk) => replies.push(String(chunk)));

    input.end(
      `${line({ id: 'c', url: { toString: 1 }, name: 'later' })}\n${line({ id: { toString: 1 } })}\n`,
    );
    await serveCalls(input, output, host);

    const unreadable =
      '{"status":1,"message":"Cannot convert object to primitive value","stderr":""}\n';
    expect(replies).toEqual([`${doneMarker('c')}${unreadable}`, `${doneMarker('')}${unreadable}`]);
  });

  it('answers each request line, skips blank lines and answers a line it cannot read', async () => {
    const { host, chunks } = hostOf();
    const input = new PassThrough();
    const output = new PassThrough();
    const replies: string[] = [];
    output.on('data', (chunk) => replies.push(String(chunk)));

    input.end(
      `\n${line({ id: 'a', url: TARGETS, name: 'later', arguments: [1] })}\nnot json\n${line({
        id: 'b',
        url: TARGETS,
        name: 'bigValue',
      })}\n`,
    );
    await serveCalls(input, output, host);

    const unsent = 'the reply cannot be sent: Do not know how to serialize a BigInt';
    expect(replies).toEqual([
      `${doneMarker('a')}{"status":0,"value":2,"stderr":""}\n`,
      `${doneMarker('')}{"status":1,"message":"Unexpected token 'o', \\"not json\\" is not valid JSON","stderr":""}\n`,
      `${doneMarker('b')}{"status":1,"message":"${unsent}","stderr":""}\n`,
    ]);
    expect(chunks).toEqual([]);
  });

  it('reports a promise a call left rejected to the host', async () => {
    const { host, chunks } = hostOf();
    const input = new PassThrough();
    input.end();

    await serveCalls(input, new PassThrough(), host);
    const added = process
      .listeners('unhandledRejection')
      .filter((item) => !listeners.includes(item));
    for (const listener of added) {
      Reflect.apply(listener, process, [new Error('late'), Promise.resolve()]);
    }

    expect(added.length).toBe(1);
    expect(chunks).toEqual(['a call left a rejected promise: late\n']);
  });

  it('fails when the reply cannot be written', async () => {
    const { host } = hostOf();
    const input = new PassThrough();
    const output = new Writable({
      write(_chunk, _encoding, done) {
        done(new Error('closed'));
      },
    });
    output.on('error', () => undefined);
    input.end(`${line({ url: TARGETS, name: 'later', arguments: [1] })}\n`);

    await expect(serveCalls(input, output, host)).rejects.toThrow('closed');
  });

  it('completes the write of a reply whose callback gets no error', async () => {
    const { host } = hostOf();
    const input = new PassThrough();
    const written: string[] = [];
    const output = new Writable({
      write(chunk, _encoding, done) {
        written.push(String(chunk));
        Reflect.apply(done, undefined, [undefined]);
      },
    });
    input.end(`${line({ id: 'a', url: TARGETS, name: 'later', arguments: [1] })}\n`);

    await serveCalls(input, output, host);

    expect(written).toEqual([`${doneMarker('a')}{"status":0,"value":2,"stderr":""}\n`]);
  });
});

describe('the call server entry', () => {
  it('serves the calls of stdin to stdout when the file is run as the main script', async () => {
    const stdin = new PassThrough();
    const stdout = new PassThrough();
    const replies: string[] = [];
    stdout.on('data', (chunk) => replies.push(String(chunk)));
    vi.spyOn(process, 'argv', 'get').mockReturnValue(['node', NODE_CALLS]);
    replaceStream('stdin', stdin);
    replaceStream('stdout', stdout);
    stdin.end(`${line({ id: 'a', url: TARGETS, name: 'later', arguments: [2] })}\n`);

    await import(`${NODE_CALLS}?entry`);
    await vi.waitFor(() => {
      expect(replies).toEqual([`${doneMarker('a')}{"status":0,"value":4,"stderr":""}\n`]);
    });
  });

  it('stops with exit code 1 and reports it when the reply cannot be written', async () => {
    const stdin = new PassThrough();
    const stdout = new Writable({
      write(_chunk, _encoding, done) {
        done(new Error('output lost'));
      },
    });
    const written: string[] = [];
    stdout.on('error', () => undefined);
    vi.spyOn(process, 'argv', 'get').mockReturnValue(['node', NODE_CALLS]);
    replaceStream('stdin', stdin);
    replaceStream('stdout', stdout);
    vi.spyOn(process.stderr, 'write').mockImplementation((chunk) => {
      written.push(String(chunk));
      return true;
    });
    stdin.end(`${line({ url: TARGETS, name: 'later', arguments: [2] })}\n`);

    await import(`${NODE_CALLS}?failing`);
    await vi.waitFor(() => {
      expect(written).toEqual(['the call server stopped: output lost\n']);
    });
    expect(process.exitCode).toBe(1);
  });
});
