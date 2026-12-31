import type { GradleOptions } from '../gradle-wrapper/gradle-process.mts';
import { gradleTarget, pinnedGradleVersion } from '../gradle-wrapper/gradle-command.mts';
import { gradleOptions } from '../gradle-wrapper/gradle-invocation.mts';
import { type GradleResult, runGradle } from '../gradle-wrapper/gradle-process.mts';
import { gradleLog, withGradleLog } from '../gradle-wrapper/diagnostics/failure-log.mts';
import { condenseFailure, isRateLimited } from '../gradle-wrapper/diagnostics/failure-text.mts';
import {
  gradleEnvironmentError,
  gradleSpawnFailure,
} from '../gradle-wrapper/diagnostics/environment-failure.mts';
import { shortRunEnvironment, toolSlots } from '../../maven/parallel/slots/tool-slots.mts';
import { memoryAdvice } from '../gradle-wrapper/memory/gradle-memory.mts';
import { leanRerun } from '../gradle-wrapper/memory/lean-rerun.mts';
import { runnerEnvironment } from '../../maven/parallel/calls/call-environment.config.mts';
import { type FailedToolRecord } from '../gradle-wrapper/partial/failed-tool-tasks.mts';
import { usesConfigRetries } from '../../../../shared/conventions/tool-precedence.mts';
import { failingTestsOf } from '../gradle-reports/failing-tests.mts';
import { failingTestsError } from '../../builds/test-failures.mts';
import { presetLabel, withCompileErrors } from '../../builds/compile-errors/compile-findings.mts';
import { MINUTE_MS } from '../../../../shared/analyzer-timeouts/analyzer-timeouts.mts';
import { fieldOf, textOf, textsOf } from '../../../../shared/values/readers.mts';
import { type JavaPolicy } from '../typed/java-values.mts';
import type { JavaBudget } from '../typed/java-run-options.mts';

type StageCheck = {
  readonly reportBase: string;
  readonly since: number;
  readonly checkTests: boolean;
  readonly policy?: JavaPolicy;
  readonly command: string;
  readonly budget: JavaBudget;
  readonly failedTools?: FailedToolRecord | undefined;
  readonly attempt?: 'first' | 'second' | undefined;
};
type StageRun = Omit<StageCheck, 'command' | 'attempt'> & {
  readonly args: unknown;
  readonly projectRoot: string;
  readonly gradle: string | undefined;
  readonly spawn: GradleOptions['spawn'];
  readonly environment?: Readonly<Record<string, string | undefined>> | undefined;
  readonly warn?: { readonly write: (text: string) => unknown } | undefined;
};
type Attempt = {
  readonly args: readonly string[];
  readonly environment: StageRun['environment'];
};
type AttemptContext = Pick<StageRun, 'projectRoot' | 'gradle' | 'policy' | 'budget' | 'spawn'>;

function runOnce(
  run: Attempt,
  { projectRoot, gradle, policy, budget, spawn }: AttemptContext,
): { command: string; result: GradleResult } {
  const target = gradleTarget({
    projectRoot,
    configured: gradle,
    args: run.args,
    environment: run.environment,
  });
  const command = textOf(fieldOf(target, 'command'));
  const buildEnvironment =
    policy?.quick === true && run.environment !== undefined
      ? shortRunEnvironment(run.environment, 'JAVA_TOOL_OPTIONS')
      : run.environment;
  const options = { projectRoot, budget, spawn, environment: buildEnvironment };
  const result = runGradle(
    command,
    textsOf(fieldOf(target, 'args')),
    gradleOptions(fieldOf(target, 'shell'), options),
  );
  return { command, result };
}
const CLOCK_SLACK_MS = 1000;
const SECOND = 'second';
const RATE_LIMIT_ADVICE =
  'A package repository rate-limited the build (HTTP 429), so this is not a problem in the project: rerun later.';

type FailureContext = Pick<StageCheck, 'command' | 'budget' | 'attempt'> & {
  readonly policy: JavaPolicy;
};

function outputOf(result: GradleResult): string {
  return `${result.stdout ?? ''}\n${result.stderr ?? ''}`;
}

function failedStage(
  result: GradleResult,
  projectRoot: string,
  { policy, command, budget, attempt }: FailureContext,
): Error {
  if (result.error !== undefined) {
    return gradleSpawnFailure(result.error, { command, budget, projectRoot });
  }
  const environment = gradleEnvironmentError(outputOf(result));
  if (environment !== undefined) {
    return environment;
  }
  const detail = condenseFailure(outputOf(result), projectRoot) || 'no diagnostic output';
  const where = policy.snapshot === 'base' ? 'on the base' : 'on your change';
  const retry = isRateLimited(outputOf(result)) ? `\n${RATE_LIMIT_ADVICE}` : '';
  return new Error(
    `${textOf(presetLabel(policy.preset))} preset failed ${where}: ${detail}${retry}` +
      memoryAdvice(outputOf(result), attempt === SECOND ? 1 : toolSlots()) +
      (attempt === SECOND ? rerunAdvice(outputOf(result)) : '') +
      pathGradleAdvice(command, projectRoot),
  );
}

function rerunAdvice(output: string): string {
  return memoryAdvice(output, 1) === ''
    ? ''
    : '\nThis was the second run, with one worker and without engine sessions.';
}

function pathGradleAdvice(command: string, projectRoot: string): string {
  const pinned = command === 'gradle' ? pinnedGradleVersion(projectRoot) : undefined;
  return typeof pinned === 'string'
    ? `\nThe build pins Gradle ${pinned} in gradle/wrapper/gradle-wrapper.properties, but no gradlew script ` +
        'was found, so the gradle on the PATH ran instead: add the wrapper script or set NITPICKER_GRADLE.'
    : '';
}

export function assertGradleSucceeded(
  result: GradleResult,
  projectRoot: string,
  { reportBase, since, checkTests, policy = {}, command, budget, failedTools, attempt }: StageCheck,
): void {
  const succeeded = result.error === undefined && result.status === 0;
  const failures =
    result.error === undefined && (!succeeded || checkTests)
      ? failingTestsOf({
          reportBase,
          since,
          retriesPass: usesConfigRetries(policy['toolPrecedence']),
        })
      : [];
  const log = gradleLog(policy);
  if (failures.length > 0) {
    const error = withGradleLog(failingTestsError(failures), result, log);
    throw fieldOf(error, 'failures') === undefined
      ? Object.defineProperty(error, 'failures', { value: failures })
      : error;
  }
  if (succeeded) {
    return;
  }
  const context = { policy, command, budget, attempt };
  noteOrThrowFailure(result, projectRoot, { ...context, failedTools });
}

function noteOrThrowFailure(
  result: GradleResult,
  projectRoot: string,
  { failedTools, ...context }: FailureContext & Pick<StageCheck, 'failedTools'>,
): void {
  const stage = failedStage(result, projectRoot, context);
  const error = withGradleLog(stage, result, gradleLog(context.policy));
  if (fieldOf(result.error, 'code') === 'ETIMEDOUT') {
    const minutes = Math.round((context.budget.commandTimeoutMs ?? 0) / MINUTE_MS);
    throw Object.defineProperty(error, 'timedOut', { value: { build: 'Gradle', minutes } });
  }
  if (result.error !== undefined) {
    throw error;
  }
  const failure = withCompileErrors(error, outputOf(result), projectRoot);
  if (failedTools?.noteTasks({ output: outputOf(result), error: failure }) !== true) {
    throw failure;
  }
}

export function runGradleStage({
  args,
  projectRoot,
  gradle,
  budget,
  reportBase,
  since,
  checkTests,
  policy,
  spawn,
  environment,
  failedTools,
  warn = { write: () => undefined },
}: StageRun): void {
  const context = {
    projectRoot,
    gradle,
    budget,
    spawn,
    ...(policy === undefined ? {} : { policy }),
  };
  const first = { args: textsOf(args), environment };
  let { command, result } = runOnce(first, context);
  let freshSince = since;
  const lean =
    result.status === 0 || result.error !== undefined
      ? undefined
      : leanRerun(
          { args: first.args, environment: environment ?? runnerEnvironment() },
          outputOf(result),
          { reportBase, budget, warn },
        );
  if (lean !== undefined) {
    freshSince = Date.now() - CLOCK_SLACK_MS;
    ({ command, result } = runOnce(lean, context));
  }
  assertGradleSucceeded(result, projectRoot, {
    reportBase,
    since: freshSince,
    checkTests,
    ...(policy === undefined ? {} : { policy }),
    command,
    budget,
    failedTools,
    attempt: lean === undefined ? 'first' : SECOND,
  });
}
