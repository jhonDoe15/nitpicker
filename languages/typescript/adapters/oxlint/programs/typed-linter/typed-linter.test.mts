import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { withEngineNotices } from '../../../../../../shared/engine/notices/notice-scope.mts';
import { HEAD_POLICY_ENV } from '../../../../../../shared/head-policy.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { useTempProjects } from '../../../../../../shared/test-support/temp-projects.mts';
import { tsgolintBinary } from '../../oxlint-process.mts';
import { STAGE_DIRECTORY } from '../../stage/oxlint-stage.mts';
import { typedLinterOf } from './typed-linter-choice.mts';
import { launcherScript, withTypedLinter } from './typed-linter.mts';

const VARIABLE = 'OXLINT_TSGOLINT_PATH';
const POLICY = { tools: { eslint: { typedLinter: 'tsrs' } } };
const START_LIMIT_MS = 20_000;
const projectWith = useTempProjects('nitpicker-typed-linter-');

let stage: string;
let environment: Environment;

function linterOf(environment: Environment): string {
  return path.basename(environment[VARIABLE] ?? '');
}

function environmentWith(policy: unknown): Environment {
  const file = path.join(stage, 'policy.json');
  writeFileSync(file, JSON.stringify(policy));
  return { [HEAD_POLICY_ENV]: file };
}

beforeEach(() => {
  stage = projectWith({});
  environment = environmentWith(POLICY);
  mkdirSync(path.join(stage, STAGE_DIRECTORY));
});

async function linterUsed(settings: Environment, unfilteredKeys = false) {
  const { value, runNotes } = await withEngineNotices(() =>
    withTypedLinter({ stage, environment: settings, unfilteredKeys }, (linter) =>
      Promise.resolve(linter),
    ),
  );
  return { linter: value, notes: runNotes.map(({ message }) => message) };
}

describe('the linter of the type-aware pass', () => {
  it.each([
    { tools: { eslint: { typedLinter: 'tsgolint' } } },
    { tools: { typescript: { compiler: 'tsgo' } } },
  ])('is tsgolint when the config is %j', async (policy) => {
    const { linter, notes } = await linterUsed(environmentWith(policy));

    expect(linter[VARIABLE]).toBe(tsgolintBinary());
    expect(notes).toEqual([]);
  });

  it('is tsgolint by default where the engine did not filter the deprecated keys', async () => {
    const { linter, notes } = await linterUsed({}, true);

    expect(linter[VARIABLE]).toBe(tsgolintBinary());
    expect(notes).toEqual([]);
  });

  it('is tsgolint by default, without a note, when no build of tsrs is there', async () => {
    const { linter, notes } = await linterUsed({ TSRS_BINARY: '/missing/tsrs' });

    expect(linter[VARIABLE]).toBe(tsgolintBinary());
    expect(notes).toEqual([]);
  });

  it('is tsgolint, with a note, when the config names tsrs and no build of it is there', async () => {
    const { linter, notes } = await linterUsed({ ...environment, TSRS_BINARY: '/missing/tsrs' });

    const why =
      process.platform === 'win32'
        ? 'the linter inside tsrs cannot start on Windows'
        : 'no tsrs build is installed';
    expect(linter[VARIABLE]).toBe(tsgolintBinary());
    expect(notes).toEqual([`The type-aware lint rules ran in tsgolint instead: ${why}.`]);
  });
});

describe.skipIf(process.platform === 'win32')('the linter inside tsrs', () => {
  it('is the default', async () => {
    const { linter, notes } = await linterUsed({});

    expect(linterOf(linter)).toBe('tsrs-lint');
    expect(notes).toEqual([]);
  });

  it('runs where the engine did not filter the deprecated keys when the config names it', async () => {
    const { linter } = await linterUsed(environment, true);

    expect(linterOf(linter)).toBe('tsrs-lint');
  });

  it('starts, in the order of the TypeScript compiler', async () => {
    const { linter, notes } = await linterUsed(environment);

    expect(linterOf(linter)).toBe('tsrs-lint');
    expect(linter['TSRS_FAST']).toBe('0');
    expect(notes).toEqual([]);
    const started = spawnSync(linter[VARIABLE] ?? '', ['headless'], {
      input: '{"version":2,"configs":[]}',
      encoding: 'utf8',
      timeout: START_LIMIT_MS,
    });
    expect([started.status, started.stderr]).toEqual([0, '']);
  });

  it('starts the later passes of a stage with the launcher that may be running already', async () => {
    const { linter: first } = await linterUsed(environment);
    const launcher = first[VARIABLE] ?? '';
    writeFileSync(launcher, 'left alone');

    const { linter: second } = await linterUsed(environment);

    expect(second[VARIABLE]).toBe(launcher);
    expect(readFileSync(launcher, 'utf8')).toBe('left alone');
  });

  it('reports what a type-aware rule finds', async () => {
    const { linter } = await linterUsed(environment);
    const file = path.join(stage, 'a.ts');
    writeFileSync(file, 'for (const key in [1]) {\n  console.log(key);\n}\n');
    writeFileSync(path.join(stage, 'tsconfig.json'), '{"compilerOptions":{"strict":true}}');

    const { stdout } = spawnSync(linter[VARIABLE] ?? '', ['headless'], {
      input: JSON.stringify({
        version: 2,
        configs: [{ file_paths: [file], rules: [{ name: 'no-for-in-array' }] }],
      }),
      cwd: stage,
      encoding: 'utf8',
      timeout: START_LIMIT_MS,
    });

    expect(stdout.match(/"rule":"[^"]+"/gu)).toEqual(['"rule":"no-for-in-array"']);
  });

  it('fails the pass it fails in, and says how to go back to tsgolint', async () => {
    const cause = new Error('oxlint failed: no report');
    const lint = vi.fn(() => Promise.reject(cause));

    await expect(
      withTypedLinter({ stage, environment, unfilteredKeys: false }, lint),
    ).rejects.toThrow(
      expect.objectContaining({
        message:
          'oxlint failed: no report\nThe type-aware rules ran in the linter inside tsrs. To run them in tsgolint, set "typedLinter": "tsgolint" under "tools.eslint" in nitpicker.config.json.',
        cause,
      }),
    );
    expect(lint).toHaveBeenCalledTimes(1);
  });

  it('gives its reason when it cannot start', () => {
    const broken = path.join(stage, 'broken');
    writeFileSync(broken, '#!/bin/sh\necho boom >&2\nexit 3\n', { mode: 0o700 });

    expect(typedLinterOf(POLICY, { TSRS_BINARY: broken })).toEqual({
      name: 'tsgolint',
      insteadOfTsrs: 'tsrs (TSRS_BINARY) cannot start (boom)',
    });
  });
});

describe('the linter on Windows', () => {
  it('is tsgolint, with the reason', () => {
    expect(typedLinterOf(POLICY, {}, 'win32')).toEqual({
      name: 'tsgolint',
      insteadOfTsrs: 'the linter inside tsrs cannot start on Windows',
    });
    expect(typedLinterOf({}, {}, 'win32')).toEqual({ name: 'tsgolint' });
  });
});

describe.skipIf(process.platform === 'win32')('the launcher', () => {
  it('starts an executable whose path has quotes and spaces, and passes the arguments on', () => {
    const folder = mkdtempSync(path.join(stage, "it's a "));
    const tool = path.join(folder, 'tool');
    writeFileSync(tool, '#!/bin/sh\necho "$@"\n', { mode: 0o700 });
    const launcher = path.join(folder, 'launcher');
    writeFileSync(launcher, launcherScript(tool), { mode: 0o700 });

    const { stdout } = spawnSync(launcher, ['headless', 'a b'], {
      encoding: 'utf8',
      timeout: START_LIMIT_MS,
    });

    expect(stdout).toBe('--lint headless a b\n');
  });
});
