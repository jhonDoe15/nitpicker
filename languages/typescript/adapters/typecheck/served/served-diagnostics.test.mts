import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { type Server, type Socket, createServer } from 'node:net';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, beforeEach, describe, expect, it } from 'vitest';
import { PACKAGE_ROOT } from '../../../../../core/tooling/tool-resolution.mts';
import { TYPED_SERVER_VARIABLE } from '../../../../../shared/engine/typed-server/typed-server.mts';
import { fieldOf, parseJson } from '../../../../../shared/values/readers.mts';
import { loadTypeScript, preEmitResult } from '../typescript-program.mts';
import { TYPECHECK_COMMAND, collectedFrom, servedCollected } from './served-diagnostics.mts';

const CONFIG = '/work/app/tsconfig.json';

const diagnostic = (fileName: string | undefined, code: number) => ({
  fileName,
  pos: 3,
  end: 7,
  code,
  category: 1,
  text: `problem ${String(code)}`,
});

const ANSWERED = {
  status: 0,
  stderr: 'type check: 1 diagnostics',
  findings: {
    rootFiles: 2,
    configErrors: [diagnostic(CONFIG, 5023)],
    program: [diagnostic('/work/app/tsconfig.base.json', 5101)],
    diagnostics: [diagnostic('/work/app/src/a.ts', 2322)],
    files: { complete: ['/work/app/src/a.ts', '/work/lib/b.ts'], scoped: ['/work/app/src/a.ts'] },
  },
};

// What the stand-in server does with a job line: send an answer, hang up, or stay silent until the caller gives up.
const HANG_UP = Symbol('hang up');
const SILENT = Symbol('silent');
type Reply = string | typeof HANG_UP | typeof SILENT;

// One stand-in compiler server for the file: each test sets its reply and reads the jobs it was sent.
let folder: string;
let address: string;
let server: Server;
let reply: (line: string) => Reply;
const jobs: string[] = [];

function answered(socket: Socket, line: string): void {
  jobs.push(line);
  const answer = reply(line);
  if (answer === HANG_UP) {
    socket.destroy();
  } else if (answer !== SILENT) {
    socket.end(`${answer}\n`);
  }
}

beforeAll(async () => {
  folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-served-typecheck-'));
  address = path.join(folder, 'typed.sock');
  server = createServer((socket) => {
    let received = '';
    socket.setEncoding('utf8');
    socket.on('data', (chunk: string) => {
      received += chunk;
      const end = received.indexOf('\n');
      if (end >= 0) {
        answered(socket, received.slice(0, end));
      }
    });
  });
  await new Promise<void>((resolve, reject) => {
    server.once('error', reject);
    server.listen(address, resolve);
  });
});

afterAll(async () => {
  await new Promise<void>((resolve) => {
    server.close(() => {
      resolve();
    });
  });
  rmSync(folder, { recursive: true, force: true });
});

beforeEach(() => {
  jobs.splice(0);
  reply = () => HANG_UP;
});

describe('collectedFrom', () => {
  it('collects what the shared server sent as a compiler of the check own would', () => {
    expect(collectedFrom(ANSWERED, CONFIG)).toEqual({
      hasRootFiles: true,
      configErrors: [{ ...diagnostic(undefined, 5023), pos: -1, end: -1 }],
      diagnostics: [
        { ...diagnostic(undefined, 5101), pos: -1, end: -1 },
        diagnostic('/work/app/src/a.ts', 2322),
      ],
      files: ANSWERED.findings.files,
    });
  });

  it('leaves the files out when the call named no scoped tsconfig', () => {
    const findings = { ...ANSWERED.findings, rootFiles: 0, files: null };
    const collected = collectedFrom({ ...ANSWERED, findings }, CONFIG);
    expect(collected?.files).toBeUndefined();
    expect(collected?.hasRootFiles).toBe(false);
  });

  it('gives nothing for a refused or malformed answer', () => {
    expect(collectedFrom({ status: 3, stderr: 'types unavailable' }, CONFIG)).toBeUndefined();
    const malformed = { ...ANSWERED.findings, diagnostics: [{ code: 'x' }] };
    expect(collectedFrom({ ...ANSWERED, findings: malformed }, CONFIG)).toBeUndefined();
    const noCount = { ...ANSWERED.findings, rootFiles: 'two' };
    expect(collectedFrom({ ...ANSWERED, findings: noCount }, CONFIG)).toBeUndefined();
    const noScoped = { ...ANSWERED.findings, files: { complete: ['/work/app/src/a.ts'] } };
    expect(collectedFrom({ ...ANSWERED, findings: noScoped }, CONFIG)).toBeUndefined();
    const badNames = { ...ANSWERED.findings, files: { complete: [1], scoped: [] } };
    expect(collectedFrom({ ...ANSWERED, findings: badNames }, CONFIG)).toBeUndefined();
  });
});

describe('servedCollected', () => {
  const request = (environment: Record<string, string>) => ({
    configPath: CONFIG,
    scopedConfigPath: '/work/app/tsconfig.scoped.json',
    compiler: 'tsgo' as const,
    environment,
  });

  it('asks the run server to type check the tsconfig with the run compiler', async () => {
    reply = () => JSON.stringify(ANSWERED);
    const collected = await servedCollected(request({ [TYPED_SERVER_VARIABLE]: address }));
    expect(collected?.diagnostics).toHaveLength(2);
    const job = parseJson(jobs[0] ?? '');
    expect(fieldOf(job, 'command')).toBe(TYPECHECK_COMMAND);
    expect(fieldOf(job, 'args')).toEqual([
      '--compiler',
      expect.stringMatching(/tsc(?:\.exe)?$/u),
      '--project',
      CONFIG,
      '--scoped',
      '/work/app/tsconfig.scoped.json',
    ]);
  });

  it('names the folder whose files the check reports', async () => {
    reply = () => JSON.stringify(ANSWERED);
    await servedCollected({
      ...request({ [TYPED_SERVER_VARIABLE]: address }),
      scopedConfigPath: undefined,
      reportedRoot: '/work/app',
    });
    expect(fieldOf(parseJson(jobs[0] ?? ''), 'args')).toEqual([
      '--compiler',
      expect.stringMatching(/tsc(?:\.exe)?$/u),
      '--project',
      CONFIG,
      '--reported',
      '/work/app',
    ]);
  });

  it('names no scoped tsconfig when the check has none', async () => {
    reply = () => JSON.stringify(ANSWERED);
    await servedCollected({
      ...request({ [TYPED_SERVER_VARIABLE]: address }),
      scopedConfigPath: undefined,
    });
    expect(fieldOf(parseJson(jobs[0] ?? ''), 'args')).toEqual([
      '--compiler',
      expect.stringMatching(/tsc(?:\.exe)?$/u),
      '--project',
      CONFIG,
    ]);
  });

  it('leaves the check to its own compiler when no server answers', async () => {
    expect(await servedCollected(request({}))).toBeUndefined();
    expect(await servedCollected(request({ [TYPED_SERVER_VARIABLE]: address }))).toBeUndefined();
    const missing = path.join(tmpdir(), `nitpicker-no-typecheck-server-${String(process.pid)}`);
    expect(await servedCollected(request({ [TYPED_SERVER_VARIABLE]: missing }))).toBeUndefined();
  });

  it('gives up on a server that does not answer in time', async () => {
    reply = () => SILENT;
    const answer = await servedCollected({
      ...request({ [TYPED_SERVER_VARIABLE]: address }),
      limitMs: 50,
    });
    expect(answer).toBeUndefined();
  });
});

describe('preEmitResult on the native engine', () => {
  it('takes the diagnostics the run server answered instead of opening its own compiler', async () => {
    const configPath = path.join(folder, 'tsconfig.json');
    writeFileSync(
      configPath,
      JSON.stringify({ compilerOptions: { strict: true, types: [], lib: ['ES2022'] } }),
    );
    const findings = {
      ...ANSWERED.findings,
      configErrors: [],
      program: [],
      diagnostics: [diagnostic(undefined, 2322)],
    };
    reply = () => JSON.stringify({ ...ANSWERED, findings });
    const result = await preEmitResult({
      ts: loadTypeScript(PACKAGE_ROOT),
      engine: 'native',
      configPath,
      configName: 'tsconfig.json',
      projectRoot: folder,
      projectNative: undefined,
      environment: { [TYPED_SERVER_VARIABLE]: address },
    });
    expect(result.diagnostics.map(({ code, messageText }) => [code, messageText])).toEqual([
      [2322, 'problem 2322'],
    ]);
    expect(result.files).toEqual(ANSWERED.findings.files);
    expect(jobs).toHaveLength(1);
  });
});
