import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import type { TypecheckOptions } from '../../static-checks/arguments.mts';
import type { EslintOptions } from '../arguments.mts';
import type { EslintFinding } from '../typed/engine.mts';
import { withCarriedTypecheck } from './carried-typecheck.mts';
import { answerFile, TYPE_CHECK_JOB, typeCheckArguments } from './type-check-job.mts';

const CARRIED = { NITPICKER_ESLINT_CARRIED: 'eslint-errors,typescript-typecheck' };
const JOB_LINE = '{"command":"typescript-typecheck","args":[]}';

function runWith(environment: EslintOptions['environment']) {
  const options: EslintOptions = {
    analyzerName: 'eslint-lint',
    projectRoot: '/project',
    policyRoot: '/policy',
    toolRoot: '/tool',
    timeoutMs: 1000,
    eslintCliPath: undefined,
    liveProjectRoot: '/live',
    configRelativePath: 'eslint.config.mjs',
    patterns: [],
    policyFiles: [],
    environment,
  };
  return { options, inherited: {} };
}

function finding(tool: string, message: string): EslintFinding {
  return {
    tool,
    rule: 'r',
    path: 'a.ts',
    identity: message,
    message,
    classification: 'enforceable',
  };
}

function lintAnswering(answer: string | undefined) {
  const jobs: { file: string; line: string }[] = [];
  async function lint({ environment }: EslintOptions): Promise<EslintFinding[]> {
    const file = environment[TYPE_CHECK_JOB];
    if (file !== undefined) {
      jobs.push({ file, line: readFileSync(file, 'utf8') });
      if (answer !== undefined) {
        writeFileSync(answerFile(file), answer);
      }
    }
    return Promise.resolve([finding('eslint-lint', 'linted')]);
  }
  return { jobs, lint };
}

async function asking({ beside, projectRoot }: TypecheckOptions): Promise<EslintFinding[]> {
  const first = await beside?.(JOB_LINE);
  const second = await beside?.(JOB_LINE);
  return [finding('typescript-typecheck', JSON.stringify([projectRoot, first, second]))];
}

describe('the type check that a lint carries', () => {
  it('hands its job to the lint and reports the answer once', async () => {
    const answer = '{"status":0}';
    const { jobs, lint } = lintAnswering(answer);

    const findings = await withCarriedTypecheck(runWith(CARRIED), lint, asking);

    expect(findings.map(({ tool, message }) => [tool, message])).toEqual([
      ['eslint-lint', 'linted'],
      ['typescript-typecheck', JSON.stringify(['/project', answer, undefined])],
    ]);
    expect(jobs.map(({ line }) => line)).toEqual([JOB_LINE]);
    expect(jobs.map(({ file }) => existsSync(path.dirname(file)))).toEqual([false]);
  });

  it('lints alone when the lint carries no type check', async () => {
    const { jobs, lint } = lintAnswering(undefined);
    const run = runWith({ NITPICKER_ESLINT_CARRIED: 'eslint-errors' });

    const findings = await withCarriedTypecheck(run, lint, asking);

    expect([findings.length, jobs]).toEqual([1, []]);
  });

  it('leaves a job that no engine call answered to the type check itself', async () => {
    const { lint } = lintAnswering(undefined);

    const findings = await withCarriedTypecheck(runWith(CARRIED), lint, asking);

    expect(findings.at(1)?.message).toBe(JSON.stringify(['/project', null, null]));
  });

  it('keeps the findings of the lint when the check failed, with the reason as a tool error', async () => {
    const { lint } = lintAnswering('{"status":1,"stderr":"the checker crashed"}');

    const findings = await withCarriedTypecheck(runWith(CARRIED), lint, asking);

    expect(findings.map(({ tool, classification }) => [tool, classification])).toEqual([
      ['eslint-lint', 'enforceable'],
      ['typescript-typecheck', 'tool-error'],
    ]);
    expect(findings.at(1)?.message).toMatch(
      /^The type check that eslint-lint runs failed: the checker crashed\. See \S+$/u,
    );
  });

  it('fails with the error of the lint, after the type check ended', async () => {
    let hasEnded = false;
    async function typecheck(options: TypecheckOptions): Promise<EslintFinding[]> {
      const findings = await asking(options);
      hasEnded = true;
      return findings;
    }

    await expect(
      withCarriedTypecheck(
        runWith(CARRIED),
        () => Promise.reject(new Error('no config')),
        typecheck,
      ),
    ).rejects.toThrow('no config');
    expect(hasEnded).toBe(true);
  });

  it('lints without a job when the type check ends before it asks', async () => {
    const { jobs, lint } = lintAnswering(undefined);

    const findings = await withCarriedTypecheck(runWith(CARRIED), lint, () =>
      Promise.reject(new Error('no tsconfig')),
    );

    expect([jobs, findings.map(({ classification }) => classification)]).toEqual([
      [],
      ['enforceable', 'tool-error'],
    ]);
  });
});

describe('the arguments of an engine call that checks the types too', () => {
  it('names the job and its answer, and nothing without a job', () => {
    expect([typeCheckArguments({}), typeCheckArguments({ [TYPE_CHECK_JOB]: '/run/job' })]).toEqual([
      [],
      ['--type-check', '/run/job', '--type-check-out', '/run/job.answer'],
    ]);
  });
});
