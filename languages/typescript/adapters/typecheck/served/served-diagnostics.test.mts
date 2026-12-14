import { mkdtempSync, rmSync } from 'node:fs';
import { type Server, createServer } from 'node:net';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { TYPED_SERVER_VARIABLE } from '../../../../../shared/engine/typed-server/typed-server.mts';
import { fieldOf, parseJson } from '../../../../../shared/values/readers.mts';
import { collectedFrom, servedCollected } from './served-diagnostics.mts';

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

const cleanups: (() => void)[] = [];

afterEach(() => {
  for (const cleanup of cleanups.splice(0)) {
    cleanup();
  }
});

function listening(
  answer: (line: string) => string | undefined,
): Promise<{ address: string; jobs: string[] }> {
  const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-served-typecheck-'));
  const address = path.join(folder, 'typed.sock');
  const jobs: string[] = [];
  const server: Server = createServer((socket) => {
    let received = '';
    socket.setEncoding('utf8');
    socket.on('data', (chunk: string) => {
      received += chunk;
      const end = received.indexOf('\n');
      if (end < 0) {
        return;
      }
      const line = received.slice(0, end);
      jobs.push(line);
      const reply = answer(line);
      if (reply === undefined) {
        socket.destroy();
      } else {
        socket.end(`${reply}\n`);
      }
    });
  });
  cleanups.push(() => {
    server.close();
    rmSync(folder, { recursive: true, force: true });
  });
  return new Promise((resolve) => {
    server.listen(address, () => resolve({ address, jobs }));
  });
}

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
    const { address, jobs } = await listening(() => JSON.stringify(ANSWERED));
    const collected = await servedCollected(request({ [TYPED_SERVER_VARIABLE]: address }));
    expect(collected?.diagnostics).toHaveLength(2);
    const job = parseJson(jobs[0] ?? '');
    expect(fieldOf(job, 'command')).toBe('typescript-typecheck');
    expect(fieldOf(job, 'args')).toEqual([
      '--compiler',
      expect.stringMatching(/tsc(?:\.exe)?$/u),
      '--project',
      CONFIG,
      '--scoped',
      '/work/app/tsconfig.scoped.json',
    ]);
  });

  it('leaves the check to its own compiler when no server answers', async () => {
    expect(await servedCollected(request({}))).toBeUndefined();
    const { address } = await listening(() => undefined);
    expect(await servedCollected(request({ [TYPED_SERVER_VARIABLE]: address }))).toBeUndefined();
    const missing = path.join(tmpdir(), `nitpicker-no-typecheck-server-${String(process.pid)}`);
    expect(await servedCollected(request({ [TYPED_SERVER_VARIABLE]: missing }))).toBeUndefined();
  });

  it('gives up on a server that does not answer in time', async () => {
    const slow = createServer(() => undefined);
    const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-slow-typecheck-'));
    const slowAddress = path.join(folder, 'slow.sock');
    await new Promise<void>((resolve) => slow.listen(slowAddress, resolve));
    cleanups.push(() => {
      slow.close();
      rmSync(folder, { recursive: true, force: true });
    });
    const answer = await servedCollected({
      ...request({ [TYPED_SERVER_VARIABLE]: slowAddress }),
      limitMs: 50,
    });
    expect(answer).toBeUndefined();
  });
});
