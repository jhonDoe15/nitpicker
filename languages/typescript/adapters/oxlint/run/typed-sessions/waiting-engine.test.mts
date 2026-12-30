import { chmodSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it, vi } from 'vitest';
import { TYPE_CHECK_JOB } from '../../../eslint/carried/type-check-job.mts';
import { withWaitingEngine } from './waiting-engine.mts';

const START_LIMIT_MS = 30_000;
const OWN_PATHS = /(?<=--(?:compiler|project) )\S+/gu;
const root = mkdtempSync(path.join(tmpdir(), 'waiting-engine-'));
const started = path.join(root, 'started');
const told = path.join(root, 'told');
const engine = path.join(root, 'engine.sh');
writeFileSync(path.join(root, 'tsconfig.json'), '{}');
writeFileSync(
  engine,
  [
    '#!/bin/sh',
    `echo "$@" > ${JSON.stringify(started)}`,
    `cat > ${JSON.stringify(told)}.part`,
    `mv ${JSON.stringify(told)}.part ${JSON.stringify(told)}`,
    '',
  ].join('\n'),
);
chmodSync(engine, 0o755);

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function requestWith(
  environment: Readonly<Record<string, string>>,
  typedFiles = Promise.resolve<number | undefined>(undefined),
) {
  return {
    projectRoot: root,
    projectConfigPath: undefined,
    environment: { ...process.env, NITPICKER_ENGINE: engine, ...environment },
    timeoutMs: undefined,
    typedFiles,
  };
}

const CHECKED = requestWith({ [TYPE_CHECK_JOB]: '/job.json' });

describe('the engine of a lint that carries the type check', () => {
  it('opens the project before it is told what to lint', async () => {
    const run = await withWaitingEngine(CHECKED, async (waiting) => {
      await vi.waitUntil(() => existsSync(started), { timeout: START_LIMIT_MS });
      return waiting?.lint(['--files', '/a list.tsv']);
    });

    expect(run?.status).toBe(0);
    expect(readFileSync(started, 'utf8').replaceAll(OWN_PATHS, '…')).toBe(
      'typescript-lint --compiler … --project … ' +
        '--type-check /job.json --type-check-out /job.json.answer --rest-on-stdin\n',
    );
    expect(readFileSync(told, 'utf8')).toBe('--files\n/a list.tsv');
  });

  it('answers the type check of a lint that asks it nothing', async () => {
    rmSync(told);

    await expect(withWaitingEngine(CHECKED, () => Promise.resolve('linted'))).resolves.toBe(
      'linted',
    );
    expect(readFileSync(told, 'utf8')).toBe('');
  });

  it('ends with the lint that fails', async () => {
    rmSync(told);

    await expect(
      withWaitingEngine(CHECKED, () => Promise.reject(new Error('no plan'))),
    ).rejects.toThrow('no plan');
    expect(readFileSync(told, 'utf8')).toBe('');
  });
});

describe('the engine of a lint without the type check', () => {
  it('opens the project once a typed rule is known to be on, before the lint is planned', async () => {
    rmSync(started);
    const typed = Promise.withResolvers<number | undefined>();
    const run = await withWaitingEngine(requestWith({}, typed.promise), async (waiting) => {
      expect(existsSync(started)).toBe(false);
      typed.resolve(3);
      await vi.waitUntil(() => existsSync(started), { timeout: START_LIMIT_MS });
      return waiting?.lint(['--files', '/list.tsv']);
    });

    expect(run?.status).toBe(0);
    expect(readFileSync(started, 'utf8').replaceAll(OWN_PATHS, '…')).toBe(
      'typescript-lint --compiler … --project … --rest-on-stdin\n',
    );
    expect(readFileSync(told, 'utf8')).toBe('--files\n/list.tsv');
  });

  it('starts no engine for a plan without typed rules, and leaves the call to the caller', async () => {
    rmSync(started);

    await expect(
      withWaitingEngine(requestWith({}), async (waiting) => waiting?.lint(['--files', '/a.tsv'])),
    ).resolves.toBeUndefined();
    expect(existsSync(started)).toBe(false);
  });

  it('hands the failure of an engine that started early to its caller', async () => {
    const failing = path.join(root, 'failing.sh');
    writeFileSync(failing, '#!/bin/sh\ncat > /dev/null\necho "no program" >&2\nexit 3\n');
    chmodSync(failing, 0o755);
    const request = requestWith({ NITPICKER_ENGINE: failing }, Promise.resolve(3));

    const run = await withWaitingEngine(request, async (waiting) => waiting?.lint(['--files']));

    expect([run?.status, run?.stderr]).toEqual([3, 'no program\n']);
  });
});

describe('the engine of a lint with questions about the findings', () => {
  const talking = path.join(root, 'talking.sh');
  writeFileSync(
    talking,
    [
      '#!/bin/sh',
      `while read -r line && [ "$line" != --told ]; do echo "$line" >> ${JSON.stringify(told)}; done`,
      'echo written',
      'while read -r line; do echo "{\\"asked\\":$line}"; done',
      '',
    ].join('\n'),
  );
  chmodSync(talking, 0o755);
  const project = path.join(root, 'tsconfig.json');
  const request = (binary: string) => ({
    ...requestWith({ NITPICKER_ENGINE: binary }, Promise.resolve(3)),
    hasQuestions: true,
  });

  it('answers them after its findings, until it is told that there are no more', async () => {
    rmSync(told, { force: true });
    const heard = await withWaitingEngine(request(talking), async (waiting) => {
      const before = await waiting?.staysOpen();
      const run = await waiting?.lint(['--files', '/list.tsv']);
      const answers = await Promise.all([
        waiting?.reportTypes(project, { questions: [1] }),
        waiting?.reportTypes(project, { questions: [2] }),
        waiting?.reportTypes('/other/tsconfig.json', { questions: [3] }),
      ]);
      const during = await waiting?.staysOpen();
      waiting?.close();
      const after = await waiting?.reportTypes(project, { questions: [4] });
      return { before, status: run?.status, answers, during, after };
    });

    expect(heard).toEqual({
      before: false,
      status: 0,
      answers: [{ asked: { questions: [1] } }, { asked: { questions: [2] } }, undefined],
      during: true,
      after: undefined,
    });
    expect(readFileSync(told, 'utf8')).toBe('--files\n/list.tsv\n');
  });

  it('has no answer from an engine that ended with its findings', async () => {
    const [run, answer] = await withWaitingEngine(request(engine), async (waiting) => {
      const ended = waiting?.lint(['--files']);
      waiting?.close();
      return [await ended, await waiting?.reportTypes(project, { questions: [] })] as const;
    });

    expect([run?.status, answer]).toEqual([0, undefined]);
  });
});
