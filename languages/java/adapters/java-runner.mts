import { realpathSync } from 'node:fs';
import { readHeadPolicyFile } from '../../../shared/head-policy.mts';
import { collectJavaReport } from './java-diff.mts';
import { unbuiltTopBuildNote } from './notices/unbuilt-top-build.mts';
import { withJavaCustomRules } from './custom-rules/java-custom-rules.mts';
import { moduleImportsSection } from '../../../shared/history/co-change/dependencies/module-imports.mts';
import { detectJavaBuild } from '../catalog/java-build.mts';
import { parseJavaRunnerArguments } from './java-policy.mts';
import { featureLayout } from '../../../shared/rules/features/feature-roles.mts';
import { javaStyle, javaStyleVoted } from './style/java-style.mts';
import { gradleBudget, mavenBudget } from './gradle-wrapper/gradle-budget.mts';
import { withinOutputLimit } from './reporting/output-limit/output-limit.mts';
import { compactJsonLines, writePieces } from '../../../shared/values/json/pieces/json-pieces.mts';
import {
  MINUTE_MS,
  analyzerDeadlineMs,
} from '../../../shared/analyzer-timeouts/analyzer-timeouts.mts';
import {
  TROUBLESHOOTING_ANCHORS,
  failureText,
  troubleshootingLinkOf,
  withTroubleshooting,
} from '../../../shared/messages/troubleshooting.mts';
import { TESTS_FAILED_RULE } from '../../../shared/rules/finding-parts.mts';
import { GRADLE_LOG_LINE } from './gradle-wrapper/diagnostics/failure-log.mts';
import {
  compileErrorFindings,
  compileErrorsOf,
} from '../builds/compile-errors/compile-findings.mts';
import {
  fieldOf,
  fieldsOf,
  messageOf,
  objectOf,
  optionalText,
  textOf,
} from '../../../shared/values/readers.mts';
import { type TimeBudget, budgetOf } from './typed/java-run-options.mts';
import {
  type JavaEnvironment,
  type JavaFinding,
  type JavaPolicy,
  type JavaSpawn,
  javaPolicyOf,
} from './typed/java-values.mts';
import { runAdapterMain } from '../../../shared/processes/adapter-main.mts';
import {
  INTERNAL_ERROR_RULE,
  isProgramError,
  withInternalFrames,
} from '../../../shared/messages/crashes/internal-error.mts';
import { largest } from '../../../shared/lists/lists.mts';
import { headOf } from '../../../shared/messages/cut/head-of.mts';

type Budget = TimeBudget;
type JavaSnapshotOptions = {
  readonly environment?: JavaEnvironment;
  readonly gradle?: string | undefined;
  readonly maven?: string | undefined;
  readonly policy?: JavaPolicy | undefined;
  readonly spawn?: JavaSpawn | undefined;
  readonly warn?: { readonly write: (text: string) => unknown } | undefined;
};
type JavaSnapshot = {
  readonly findings: readonly JavaFinding[];
  readonly [section: string]: unknown;
};

export const GRADLE_FAILURE_RULE = 'gradle-failure';
export const MAVEN_FAILURE_RULE = 'maven-failure';
export { INTERNAL_ERROR_RULE };
const MAX_MESSAGE_LENGTH = 4000;
const MAX_TESTS_FAILED_LENGTH = 40_000;
const PIT_RESERVE_MS = 2 * MINUTE_MS;

function truncated(message: string, rule: string): string {
  const limit = rule === TESTS_FAILED_RULE ? MAX_TESTS_FAILED_LENGTH : MAX_MESSAGE_LENGTH;
  if (message.length <= limit) {
    return message;
  }
  const link = troubleshootingLinkOf(message);
  const kept = message.replace(link ?? '', '').trimEnd();
  const logAt = kept.lastIndexOf(`\n${GRADLE_LOG_LINE}`);
  const [body, log] = logAt < 0 ? [kept, ''] : [kept.slice(0, logAt), kept.slice(logAt)];
  const cut = body.length > limit ? `${headOf(body, limit)}...` : body;
  return `${cut}${log}${link === undefined ? '' : `\n${link}`}`;
}

export function javaExecutionBudget(environment: JavaEnvironment = process.env): Budget & {
  readonly mavenCommandTimeoutMs: number;
} {
  const gradle = budgetOf(gradleBudget(environment));
  const maven = budgetOf(mavenBudget(environment));
  const configured = [
    ...(environment['NITPICKER_GRADLE_TIMEOUT_MINUTES'] === undefined ? [] : [gradle]),
    ...(environment['NITPICKER_MAVEN_TIMEOUT_MINUTES'] === undefined ? [] : [maven]),
  ];
  const budgets = configured.length === 0 ? [gradle] : configured;
  return {
    ...gradle,
    mavenCommandTimeoutMs: maven.commandTimeoutMs,
    analyzerTimeoutMs: largest(budgets.map((budget) => budget.analyzerTimeoutMs)),
  };
}

export function withPitDeadline<T extends { readonly analyzerTimeoutMs: number }>(
  budget: T,
  environment: JavaEnvironment,
  now = Date.now(),
): T & { readonly pitDeadlineMs: number } {
  const analyzerMs = analyzerDeadlineMs(environment) ?? budget.analyzerTimeoutMs;
  return { ...budget, pitDeadlineMs: now + analyzerMs - PIT_RESERVE_MS };
}

function snapshotOf(
  { findings, imports, runNotes = [] }: ReturnType<typeof collectJavaReport>,
  history: unknown,
): JavaSnapshot {
  return {
    findings,
    ...moduleImportsSection(imports, history),
    ...(runNotes.length === 0 ? {} : { runNotes }),
  };
}

export function analyzeJavaSnapshot(
  projectRoot: string,
  {
    environment = process.env,
    gradle = environment['NITPICKER_GRADLE'],
    maven = environment['NITPICKER_MAVEN'],
    policy,
    spawn,
    warn,
  }: JavaSnapshotOptions = {},
): JavaSnapshot {
  try {
    const report = withJavaCustomRules(
      {
        headPolicy: readHeadPolicyFile(environment),
        projectRoot,
        rulesRoot: policy?.policyRoot ?? projectRoot,
        environment,
      },
      (withRules) =>
        collectJavaReport(projectRoot, {
          gradle: gradle || undefined,
          maven: maven || undefined,
          environment: withRules,
          policy,
          spawn,
          warn,
          budget: withPitDeadline(javaExecutionBudget(), environment),
        }),
    );
    return snapshotOf(report, policy?.history);
  } catch (error) {
    return failedSnapshot(error, projectRoot, policy);
  }
}

function failedSnapshot(
  error: unknown,
  projectRoot: string,
  policy: JavaSnapshotOptions['policy'],
): JavaSnapshot {
  const preset = policy?.preset ?? 'java';
  const compileErrors = policy?.snapshot === 'base' ? [] : compileErrorsOf(error);
  if (compileErrors.length > 0) {
    return { findings: compileErrorFindings(compileErrors, preset) };
  }
  const unbuilt = unbuiltTopBuildNote(error, projectRoot, preset);
  if (unbuilt !== undefined) {
    return { findings: [], runNotes: [unbuilt] };
  }
  const rule = failureRule(error, projectRoot, policy?.['buildTool']);
  return {
    findings: [
      {
        tool: preset,
        rule,
        path: '.',
        identity: rule,
        message: truncated(failureMessage(error, rule, preset), rule),
        classification: 'tool-error',
      },
    ],
  };
}

function springPolicy({
  spring,
  featureFolders,
  layout,
  springRoles,
}: Readonly<Record<string, unknown>>): JavaPolicy {
  return {
    ...(spring === true ? { spring } : {}),
    ...(featureFolders === true ? { featureFolders } : {}),
    ...(layout === undefined ? {} : { layout: featureLayout(objectOf(layout)) }),
    ...(springRoles === undefined ? {} : { springRoles }),
  };
}

export function withHeadPolicy(policy: JavaPolicy, headPolicy: unknown): JavaPolicy {
  const fields = fieldsOf(headPolicy);
  const { conventions, kotlin, history } = fields;
  return {
    ...policy,
    conventions: conventions === undefined ? undefined : fieldsOf(conventions),
    javaStyle: javaStyle(conventions),
    ...(javaStyleVoted(fieldOf(headPolicy, 'votedConventions')) ? { javaStyleVoted: true } : {}),
    ...springPolicy(fields),
    kotlinFormatter: optionalText(fieldOf(kotlin, 'formatter')) ?? policy.kotlinFormatter,
    ...(kotlin === undefined ? {} : { kotlinFacts: kotlin }),
    ...(history === undefined ? {} : { history }),
  };
}

function hasFailures(error: unknown): boolean {
  return (
    typeof error === 'object' &&
    error !== null &&
    'failures' in error &&
    Array.isArray(error.failures) &&
    error.failures.length > 0
  );
}

function failureRule(error: unknown, projectRoot: string, buildTool: unknown): string {
  if (hasFailures(error)) {
    return TESTS_FAILED_RULE;
  }
  if (isProgramError(error)) {
    return INTERNAL_ERROR_RULE;
  }
  return detectJavaBuild(projectRoot, optionalText(buildTool)) === 'maven'
    ? MAVEN_FAILURE_RULE
    : GRADLE_FAILURE_RULE;
}

function failureMessage(error: unknown, rule: string, preset: string): string {
  if (rule === INTERNAL_ERROR_RULE) {
    return withInternalFrames(
      textOf(
        withTroubleshooting(
          `Internal error in the ${preset} analyzer: ${messageOf(error)}`,
          TROUBLESHOOTING_ANCHORS.analyzerCrashed,
        ),
      ),
      error,
    );
  }
  const anchor =
    rule === MAVEN_FAILURE_RULE
      ? TROUBLESHOOTING_ANCHORS.mavenFails
      : TROUBLESHOOTING_ANCHORS.gradleFails;
  return textOf(failureText(error, anchor));
}

export function readRunnerPolicy(
  runnerArguments: readonly string[],
  environment: JavaEnvironment = process.env,
): { readonly projectRoot: string; readonly policy: JavaPolicy } {
  const parsed = parseJavaRunnerArguments(runnerArguments);
  const head = readHeadPolicyFile(environment);
  return {
    projectRoot: textOf(fieldOf(parsed, 'projectRoot')),
    policy: withHeadPolicy(javaPolicyOf(fieldOf(parsed, 'policy')), head),
  };
}

export function runJava(
  runnerArguments: readonly string[],
  { spawn, warn }: Pick<JavaSnapshotOptions, 'spawn' | 'warn'> = {},
): JavaSnapshot {
  const { projectRoot, policy } = readRunnerPolicy(runnerArguments);
  return analyzeJavaSnapshot(realpathSync.native(projectRoot), { policy, spawn, warn });
}

function main(runnerArguments: readonly string[]): void {
  const snapshot = runJava(runnerArguments, { warn: process.stderr });
  const { policy } = readRunnerPolicy(runnerArguments);
  const fitted = withinOutputLimit(snapshot, policy.preset ?? 'java', process.env);
  writePieces(compactJsonLines(fitted), (text) => process.stdout.write(text));
  process.stdout.write('\n');
}

const entry = { moduleFile: import.meta.filename, adapter: 'Java', main };
process.exitCode = runAdapterMain(entry, process) ?? process.exitCode;
