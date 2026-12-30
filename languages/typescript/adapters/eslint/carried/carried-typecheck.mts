import { existsSync, readFileSync } from 'node:fs';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import path from 'node:path';
import {
  trackTemporaryPath,
  untrackTemporaryPath,
} from '../../../../../core/tooling/temporary-files.mts';
import { withInternalFrames } from '../../../../../shared/messages/crashes/internal-error.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { runTemporaryFolder } from '../../../../../shared/processes/run-folder/run-folder.mts';
import { fieldOf, parseJson, textOf } from '../../../../../shared/values/readers.mts';
import { TSCONFIG_QUALITY_FILE, TYPESCRIPT_TYPECHECK } from '../../../preset/checks/constants.mts';
import { CARRIED_VARIABLE } from '../../../preset/eslint-config/production/carried-variable.mts';
import { withTypeScriptHint } from '../../hints/tool-failure-hint.mts';
import type { TypecheckOptions } from '../../static-checks/arguments.mts';
import type { BesideAnswerer } from '../../typecheck/served/beside-answerer.mts';
import type { EslintOptions } from '../arguments.mts';
import type { EslintFinding } from '../typed/engine.mts';
import { answerFile, TYPE_CHECK_JOB } from './type-check-job.mts';

const TYPECHECK_FAILED = 'typecheck-failed';
const CHECK_FAILED_STATUS = 1;

type Lint = (options: EslintOptions) => Promise<EslintFinding[]>;
type Typecheck = (options: TypecheckOptions) => Promise<EslintFinding[]>;
type LintRun = {
  readonly options: EslintOptions;
  readonly inherited: Environment;
};

function carriesTypecheck({ environment }: EslintOptions): boolean {
  return (environment[CARRIED_VARIABLE] ?? '').split(',').includes(TYPESCRIPT_TYPECHECK);
}

function typecheckOptions(
  { options, inherited }: LintRun,
  beside: BesideAnswerer,
): TypecheckOptions {
  const { projectRoot, policyRoot, toolRoot, liveProjectRoot } = options;
  return {
    analyzerName: TYPESCRIPT_TYPECHECK,
    kind: 'typecheck',
    projectRoot,
    policyRoot,
    toolRoot,
    liveProjectRoot,
    configRelativePath: TSCONFIG_QUALITY_FILE,
    ignoreRelativePath: undefined,
    includeOnly: undefined,
    exclude: undefined,
    patterns: [],
    environment: { ...inherited, ...options.environment },
    beside,
  };
}

function failedTypecheck(failure: unknown): EslintFinding {
  const error = withTypeScriptHint(failure);
  return {
    tool: TYPESCRIPT_TYPECHECK,
    rule: TYPECHECK_FAILED,
    path: '.',
    identity: TYPECHECK_FAILED,
    message: `The type check that eslint-lint runs failed: ${withInternalFrames(error.message, failure)}`,
    classification: 'tool-error',
  };
}

function answerOf(job: string): string | undefined {
  const file = answerFile(job);
  if (!existsSync(file)) {
    return undefined;
  }
  const text = readFileSync(file, 'utf8');
  const answer = parseJson(text);
  if (fieldOf(answer, 'status') === CHECK_FAILED_STATUS) {
    throw new Error(textOf(fieldOf(answer, 'stderr')));
  }
  return text;
}

async function besideLint(
  run: LintRun,
  { lint, typecheck, folder }: { lint: Lint; typecheck: Typecheck; folder: string },
): Promise<EslintFinding[]> {
  const { options } = run;
  const job = path.join(folder, 'type-check.json');
  const state = { isTaken: false };
  const asked = Promise.withResolvers<boolean>();
  const linted = Promise.withResolvers<undefined>();
  async function beside(line: string): Promise<string | undefined> {
    if (state.isTaken) {
      return undefined;
    }
    state.isTaken = true;
    await writeFile(job, line);
    asked.resolve(true);
    await linted.promise;
    return answerOf(job);
  }
  const checking = Promise.allSettled([typecheck(typecheckOptions(run, beside))]);
  async function endedUnasked(): Promise<boolean> {
    await checking;
    return false;
  }
  const isAsked = await Promise.race([asked.promise, endedUnasked()]);
  const environment = isAsked
    ? { ...options.environment, [TYPE_CHECK_JOB]: job }
    : options.environment;
  const [lintFindings] = await Promise.allSettled([lint({ ...options, environment })]);
  linted.resolve(undefined);
  const [checked] = await checking;
  if (lintFindings.status === 'rejected') {
    throw lintFindings.reason;
  }
  return [
    ...lintFindings.value,
    ...(checked.status === 'fulfilled' ? checked.value : [failedTypecheck(checked.reason)]),
  ];
}

async function runTypecheck(options: TypecheckOptions): Promise<EslintFinding[]> {
  const typecheck = await import('../../static-checks/typescript.mts');
  return typecheck.runTypecheck(options);
}

/**
 * Runs the lint, and with it the type check when the lint carries that analyzer. The type check prepares its config
 * first and hands its job to the lint's engine call, which answers it on the compilers that lint. A job that no engine
 * call took is answered as it is without a lint.
 */
export async function withCarriedTypecheck(
  run: LintRun,
  lint: Lint,
  typecheck: Typecheck = runTypecheck,
): Promise<EslintFinding[]> {
  const { options } = run;
  if (!carriesTypecheck(options)) {
    return lint(options);
  }
  const folder = trackTemporaryPath(
    await mkdtemp(path.join(runTemporaryFolder(), 'nitpicker-type-check-')),
  );
  try {
    return await besideLint(run, { lint, typecheck, folder });
  } finally {
    await rm(folder, { recursive: true, force: true });
    untrackTemporaryPath(folder);
  }
}
