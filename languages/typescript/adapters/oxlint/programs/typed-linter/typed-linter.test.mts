import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { withEngineNotices } from '../../../../../../shared/engine/notices/notice-scope.mts';
import { HEAD_POLICY_ENV } from '../../../../../../shared/head-policy.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { useTempProjects } from '../../../../../../shared/test-support/temp-projects.mts';
import { tsgolintBinary } from '../../oxlint-process.mts';
import { STAGE_DIRECTORY } from '../../stage/oxlint-stage.mts';
import { launcherScript, tsrsForLint, withTypedLinter } from './typed-linter.mts';

const VARIABLE = 'OXLINT_TSGOLINT_PATH';
const START_LIMIT_MS = 20_000;
const projectWith = useTempProjects('nitpicker-typed-linter-');

let stage: string;
let environment: Environment;

function failure(code?: string): Error {
  return new Error('oxlint failed: no report\nmore', { cause: { code } });
}

function linterOf(environment: Environment): string {
  return path.basename(environment[VARIABLE] ?? '');
}

beforeEach(() => {
  stage = projectWith({
    'policy.json': JSON.stringify({ tools: { eslint: { typedLinter: 'tsrs' } } }),
  });
  environment = { [HEAD_POLICY_ENV]: path.join(stage, 'policy.json') };
  mkdirSync(path.join(stage, STAGE_DIRECTORY));
});

async function linterUsed(settings: Environment) {
  const { value, runNotes } = await withEngineNotices(() =>
    withTypedLinter({ stage, environment: settings }, (linter) => Promise.resolve(linter)),
  );
  return { linter: value, notes: runNotes.map(({ message }) => message) };
}

describe('the linter of the type-aware pass', () => {
  it('is tsgolint unless the config names another', async () => {
    const { linter, notes } = await linterUsed({});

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

  it('gives way to tsgolint after a failure, and says so', async () => {
    const tried: string[] = [];

    const { value, runNotes } = await withEngineNotices(() =>
      withTypedLinter({ stage, environment }, (linter) => {
        tried.push(linterOf(linter));
        return tried.length === 1 ? Promise.reject(failure()) : Promise.resolve('linted');
      }),
    );

    expect(value).toBe('linted');
    expect(tried).toEqual(['tsrs-lint', path.basename(tsgolintBinary())]);
    expect(runNotes).toEqual([
      {
        tool: 'eslint-lint',
        message:
          'The type-aware lint rules ran in tsgolint instead: the linter inside tsrs failed: oxlint failed: no report.',
      },
    ]);
  });

  it('passes on the failure of tsgolint when both fail', async () => {
    const lint = vi.fn(() => Promise.reject(failure()));

    await expect(withTypedLinter({ stage, environment }, lint)).rejects.toThrow('no report');
    expect(lint).toHaveBeenCalledTimes(2);
  });

  it('is not started again after a timeout', async () => {
    const lint = vi.fn(() => Promise.reject(failure('ETIMEDOUT')));

    await expect(withTypedLinter({ stage, environment }, lint)).rejects.toThrow('no report');
    expect(lint).toHaveBeenCalledTimes(1);
  });
});

describe('the tsrs executable for linting', () => {
  it('is missing on Windows and without a tsrs build', () => {
    expect(tsrsForLint({}, 'win32')).toEqual({
      missing: 'the linter inside tsrs cannot start on Windows',
    });
    expect(tsrsForLint({ TSRS_BINARY: '/missing/tsrs' }, 'linux')).toEqual({
      missing: 'no tsrs build is installed',
    });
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
