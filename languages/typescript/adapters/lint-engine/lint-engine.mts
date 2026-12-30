import { fileURLToPath } from 'node:url';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { toolBinaryPath } from '../typed/tooling.mts';
import { parseJson } from '../../../../shared/values/readers.mts';
import {
  LINT_CONFIG,
  TEST_ENVIRONMENTS_VARIABLE,
} from '../../preset/test-environment/resolve-environment.mts';
import {
  TROUBLESHOOTING_ANCHORS,
  troubleshootingError,
} from '../../../../shared/messages/troubleshooting.mts';
import { incompatiblePackageMessage } from './compatibility/incompatible-package.mts';
import { PROJECT_LAYER_VARIABLE } from './project-layer.mts';
import type { TakeBeside } from '../eslint/carried/standards/beside-lint.mts';
import type { TestEnvironments } from '../eslint/typed/engine.mts';
import { type LintEngineOptions, projectLayerValue } from './typed/tools.mts';
import { readHeadPolicy } from '../../preset/head-policy.mts';
import { type CollectedRun, spawnCollected } from '../oxlint/oxlint-process.mts';
import { type FirstReportsListener, lintWithOxlint } from '../oxlint/oxlint-runner.mts';
import { type StartedPlan, startedPlan } from '../oxlint/plan/planned-lint.mts';
import { lintWithEslint } from '../oxlint/run/replay/eslint-replay.mts';
import { withRejectionsTraced } from '../oxlint/run/compiler-rejections.mts';
import type { Trace } from '../../../../shared/engine/engine-rows.mts';
import {
  describeProcessEnd,
  failureDetail,
} from '../../../../shared/processes/process-failure.mts';
import { nativeConfigFlags } from './compatibility/native-config.mts';
import {
  MAX_SKIPPED_FILES,
  type RuleCrash,
  nextRuleCrash,
  skippedFileArguments,
} from './crashes/rule-crashes.mts';
import { appendAll } from '../../../../shared/lists/items.mjs';
import { isOutOfMemory, outOfMemoryMessage, withEslintHeap } from './memory/eslint-heap.mts';

const ESLINT = 'eslint';

export type LintEngineRun = {
  readonly options: LintEngineOptions;
  readonly projectConfigPath?: string | undefined;
  readonly policyConfigPath: string;
  readonly testEnvironments?: TestEnvironments | undefined;
  readonly trace?: Trace | undefined;
  readonly onFirstReports?: FirstReportsListener | undefined;
  readonly plan?: StartedPlan | undefined;
  readonly takeBeside?: TakeBeside | undefined;
};

type EslintInvocation = {
  readonly options: LintEngineOptions;
  readonly projectConfigPath: string | undefined;
  readonly eslintCliPath: string;
  readonly environment: Readonly<Record<string, string | undefined>>;
  readonly crashes: RuleCrash[];
};

export type LintEngineResult = {
  readonly results: unknown;
  readonly crashes: readonly RuleCrash[];
};

const MAX_ESLINT_OUTPUT_BYTES = 50 * 1024 * 1024;

function usesEslint(): boolean {
  return readHeadPolicy().tools.eslint?.engine === ESLINT;
}

/**
 * Starts to plan a lint before its policy files are in place: the plan reads the config and the project, not them.
 * Nothing when oxlint does not run, which is what the plan is for.
 */
export function startedLintPlan(run: LintEngineRun): StartedPlan | undefined {
  return run.options.eslintCliPath !== undefined || usesEslint()
    ? undefined
    : startedPlan(run.options, eslintInvocation(run).environment);
}

export async function runLintEngine({
  options,
  projectConfigPath,
  policyConfigPath,
  testEnvironments,
  trace,
  onFirstReports,
  plan,
  takeBeside,
}: LintEngineRun): Promise<LintEngineResult> {
  const invocation = eslintInvocation({
    options,
    projectConfigPath,
    policyConfigPath,
    testEnvironments,
  });
  if (options.eslintCliPath !== undefined) {
    return {
      results: await runEslintCli(invocation, options.patterns),
      crashes: invocation.crashes,
    };
  }
  const lint = {
    options,
    environment: invocation.environment,
    projectConfigPath,
    trace,
    runEslintCli: (patterns: readonly string[], extra?: Readonly<Record<string, string>>) =>
      runEslintCli(invocation, patterns, extra),
  };
  if (usesEslint()) {
    return { results: await lintWithEslint(lint), crashes: invocation.crashes };
  }
  const linted = await lintWithOxlint({ ...lint, onFirstReports, plan, takeBeside });
  return { results: withRejectionsTraced(linted, trace), crashes: invocation.crashes };
}

function eslintInvocation({
  options,
  projectConfigPath,
  policyConfigPath,
  testEnvironments,
}: LintEngineRun): EslintInvocation {
  return {
    options,
    projectConfigPath,
    eslintCliPath: options.eslintCliPath ?? toolBinaryPath(ESLINT, { bin: 'bin/eslint.js' }),
    crashes: [],
    environment: {
      ...process.env,
      ...options.environment,
      NITPICKER_DIFF_ESLINT_POLICY_CONFIG: policyConfigPath,
      NITPICKER_DIFF_ESLINT_PROJECT_ROOT: options.projectRoot,
      NITPICKER_DIFF_ESLINT_PROJECT_CONFIG: projectConfigPath ?? '',
      [PROJECT_LAYER_VARIABLE]: projectLayerValue(readHeadPolicy().tools.eslint, {
        liveProjectRoot: options.liveProjectRoot,
        addsRules: options.configRelativePath === LINT_CONFIG,
      }),
      [TEST_ENVIRONMENTS_VARIABLE]: testEnvironmentsValue(testEnvironments),
    },
  };
}

function testEnvironmentsValue(testEnvironments: TestEnvironments | undefined): string {
  const { environment, scopes, aliases, setupFiles, globalDom }: TestEnvironments =
    testEnvironments ?? {};
  return JSON.stringify({
    environment,
    scopes: listed(scopes),
    aliases: listed(aliases),
    setupFiles: listed(setupFiles),
    globalDom,
  });
}

function listed(entries: unknown): unknown {
  return entries ?? [];
}

type EslintSpawn = {
  readonly patterns: readonly string[];
  readonly environment: Readonly<Record<string, string | undefined>>;
  readonly skipped: readonly RuleCrash[];
};

async function spawnEslint(
  invocation: EslintInvocation,
  { patterns, environment, skipped }: EslintSpawn,
): Promise<CollectedRun> {
  const { options } = invocation;
  const config = fileURLToPath(
    checkoutModuleUrl(new URL('../eslint-wrapper.config.mjs', import.meta.url)),
  );
  return spawnCollected(
    process.execPath,
    [
      invocation.eslintCliPath,
      ...nativeConfigFlags(config).flatMap((flag) => ['--flag', flag]),
      '--config',
      config,
      '--format',
      'json',
      '--no-color',
      '--no-error-on-unmatched-pattern',
      ...skippedFileArguments(skipped),
      ...patterns,
    ],
    {
      cwd: options.projectRoot,
      env: environment,
      maxBuffer: MAX_ESLINT_OUTPUT_BYTES,
      timeoutMs: options.timeoutMs,
    },
  );
}

async function runEslintCli(
  invocation: EslintInvocation,
  patterns: readonly string[],
  extraEnvironment: Readonly<Record<string, string>> = {},
): Promise<unknown> {
  const { options } = invocation;
  const environment = withEslintHeap({ ...invocation.environment, ...extraEnvironment });
  const skipped: RuleCrash[] = [];
  const attempts = Array.from({ length: MAX_SKIPPED_FILES + 1 }, () => skipped);
  for (const attempt of attempts) {
    const result = await spawnEslint(invocation, { patterns, environment, skipped: attempt });
    const crash = nextRuleCrash(result, options.projectRoot, attempt);
    if (crash === undefined) {
      assertEslintCompleted(result, options, environment['NODE_OPTIONS']);
      appendAll(invocation.crashes, attempt);
      return parsedResults(result);
    }
    attempt.push(crash);
  }
  throw new Error('ESLint crashed on more files than nitpicker skips');
}

function parsedResults(result: CollectedRun): unknown {
  try {
    return parseJson(result.stdout);
  } catch (error) {
    const detail = result.stderr.trim();
    const suffix = detail.length === 0 ? '' : `: ${detail}`;
    throw new Error(`ESLint did not produce valid JSON${suffix}`, {
      cause: error,
    });
  }
}

function assertEslintCompleted(
  result: CollectedRun,
  { timeoutMs, projectRoot }: Pick<LintEngineOptions, 'timeoutMs' | 'projectRoot'>,
  nodeOptions: string | undefined,
): void {
  if (result.error !== undefined) {
    throw spawnError(result.error, timeoutMs);
  }
  if (result.status === 0 || result.status === 1) {
    return;
  }
  if (isOutOfMemory(result.stderr)) {
    throw new Error(outOfMemoryMessage(nodeOptions));
  }
  const incompatible = incompatiblePackageMessage(failureDetail(result), { cwd: projectRoot });
  throw new Error(incompatible ?? describeProcessEnd('ESLint', result));
}

function spawnError(
  error: NonNullable<CollectedRun['error']>,
  timeoutMs: number | undefined,
): Error {
  return error.code === 'ETIMEDOUT'
    ? troubleshootingError(
        `ESLint timed out after ${String(timeoutMs)} ms`,
        TROUBLESHOOTING_ANCHORS.analyzerTimeout,
        { cause: error },
      )
    : error;
}
