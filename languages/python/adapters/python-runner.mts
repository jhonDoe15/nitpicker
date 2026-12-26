import { realpathSync } from 'node:fs';
import {
  splitRunnerOptions,
  toolErrorRow,
  withReportRoot,
} from '../../../core/tooling/runner-language/runner/runner-parts.mts';
import { MUTATION_ANALYZER_NAME, PYTHON_ANALYZER_NAME } from './python-analyzer.mts';
import { applyPythonExceptions, pythonRouteRule } from './configuration/python-exceptions.mts';
import { readPythonFindings } from './python-reports.mts';
import { ENVIRONMENT_FAILED_RULE } from './execution/environments/environment-error.mts';
import {
  TESTS_FAILED_RULE,
  TESTS_FAILED_SKIPPED_RULE,
  TESTS_NOT_RUN_RULE,
} from '../../../shared/rules/finding-parts.mts';
import {
  TROUBLESHOOTING_ANCHORS,
  testsFailAnchor,
  withTroubleshooting,
} from '../../../shared/messages/troubleshooting.mts';
import { fieldOf, fieldsOf, parseJson, textOf } from '../../../shared/values/readers.mts';
import type { IngestedFinding } from './typed/report/report-types.mts';
import type {
  ParsedArguments,
  RunnerOptions,
  RunnerReport,
  ToolFailure,
} from './typed/runner/runner-types.mts';
import type { ToolContext } from './typed/context/tool-context-types.mts';
import type { SpawnFunction } from './execution/typed/process-types.mts';
import { applyFindingPolicy } from '../../../shared/findings/finding-policy.mts';
import { applyRuleHints } from '../rules/rule-hints.mts';
import { parseRunnerArguments } from '../../../core/tooling/runner-arguments.mts';
import { precedenceToolNames } from '../../../core/tooling/runner-language/precedence-tools.mts';
import { mutationFindings } from './mutation/python-mutation.mts';
import { createToolContext, runPythonTools } from './python-tools.mts';
import { analyzerDeadlineMs } from '../../../shared/analyzer-timeouts/analyzer-timeouts.mts';
import { readHeadPolicyFile } from '../../../shared/head-policy.mts';
import { runAdapterMain } from '../../../shared/processes/adapter-main.mts';
import { reportWithEngineNotices } from '../../../shared/engine/notices/notice-scope.mts';
import { withInternalFrames } from '../../../shared/messages/crashes/internal-error.mts';

const UNEXPECTED_FAILURE_RULES: Readonly<Record<string, string>> = {
  [PYTHON_ANALYZER_NAME]: 'python-failed',
  [MUTATION_ANALYZER_NAME]: 'mutation-failed',
};
const PYTHON_OPTIONS = ['--live-root', '--python-settings', '--part', '--baseline-moves-file'];

function toolError(failure: ToolFailure, part: string = PYTHON_ANALYZER_NAME): IngestedFinding {
  return toolErrorRow(failure, part);
}

const TEST_RULES = new Set([TESTS_FAILED_RULE, TESTS_FAILED_SKIPPED_RULE, TESTS_NOT_RUN_RULE]);

function fixAnchor(
  { rule }: IngestedFinding,
  part: string,
  snapshot: string | undefined,
): string | undefined {
  if (TEST_RULES.has(rule)) {
    return testsFailAnchor(snapshot);
  }
  if (rule === ENVIRONMENT_FAILED_RULE) {
    return TROUBLESHOOTING_ANCHORS.pythonEnvironment;
  }
  return part === MUTATION_ANALYZER_NAME
    ? TROUBLESHOOTING_ANCHORS.mutmutFails
    : TROUBLESHOOTING_ANCHORS.pythonToolFails;
}

function withFixLinks(
  findings: readonly IngestedFinding[],
  part: string,
  snapshot: string | undefined,
): IngestedFinding[] {
  return findings.map((finding) =>
    finding.classification === 'tool-error'
      ? {
          ...finding,
          message: withTroubleshooting(finding.message, fixAnchor(finding, part, snapshot)),
        }
      : finding,
  );
}

function toolContext(
  { projectRoot, liveRoot, settings, policy, spawn }: RunnerOptions,
  reportRoot: string,
): ToolContext {
  return createToolContext({
    spawn,
    projectRoot,
    liveRoot,
    settings: { ...settings, testSeconds: policy.testSeconds },
    reportRoot,
    exclude: policy.exclude,
    duplicateSkippedFolders: policy.duplicateSkippedFolders,
    snapshot: policy.snapshot,
    quick: policy.quick,
    baselineRoot: policy.baselineRoot,
    conventions: policy.conventions,
    layout: fieldsOf(policy.layout),
    policyRoot: policy.policyRoot,
    toolPrecedence: policy.toolPrecedence,
    mutationScope: policy.mutationScope,
    pytestAddopts: process.env['PYTEST_ADDOPTS'],
    analyzerDeadlineMs: analyzerDeadlineMs(process.env),
  });
}

function collectMutationFindings(options: RunnerOptions): readonly IngestedFinding[] {
  return withReportRoot(PYTHON_ANALYZER_NAME, (reportRoot: string) =>
    applyFindingPolicy(
      applyPythonExceptions(
        applyRuleHints(mutationFindings(toolContext(options, reportRoot))),
        options.settings.exceptions,
      ),
      {
        exclude: options.policy.exclude,
        exceptions: options.policy.exceptions,
        routeRule: pythonRouteRule,
      },
    ),
  );
}

function collectPythonFindings({
  projectRoot,
  liveRoot,
  settings,
  policy,
  spawn,
}: RunnerOptions): RunnerReport {
  return withReportRoot(PYTHON_ANALYZER_NAME, (reportRoot: string) => {
    const failures = runPythonTools(
      toolContext({ projectRoot, liveRoot, settings, policy, spawn }, reportRoot),
    );
    if (failures.length > 0) {
      return { findings: failures.map((failure) => toolError(failure)) };
    }
    const { findings, ...sections } = readPythonFindings({
      projectRoot,
      reportRoot,
      crapLimit: policy.crapLimit,
      policy,
      exceptions: settings.exceptions,
    });
    return {
      findings: applyFindingPolicy(applyPythonExceptions(findings, settings.exceptions), {
        ...policy,
        inventoryTool: PYTHON_ANALYZER_NAME,
        routeRule: pythonRouteRule,
      }),
      ...sections,
    };
  });
}

export function analyzePythonSnapshot({
  part = PYTHON_ANALYZER_NAME,
  ...options
}: RunnerOptions & { readonly part?: string }): RunnerReport {
  const snapshot = options.policy.snapshot;
  try {
    const report =
      part === MUTATION_ANALYZER_NAME
        ? { findings: collectMutationFindings(options) }
        : collectPythonFindings(options);
    return { ...report, findings: withFixLinks(report.findings, part, snapshot) };
  } catch (error) {
    return {
      findings: withFixLinks(
        [
          toolError(
            {
              rule: textOf(fieldOf(error, 'rule') ?? UNEXPECTED_FAILURE_RULES[part]),
              message: withInternalFrames(
                error instanceof Error ? error.message : String(error),
                error,
              ),
            },
            part,
          ),
        ],
        part,
        snapshot,
      ),
    };
  }
}

export function parsePythonArguments(argumentList: readonly string[]): ParsedArguments {
  const { own, shared } = splitRunnerOptions(argumentList, PYTHON_OPTIONS);
  const { projectRoot = '', policy } = parseRunnerArguments(shared, {
    runner: 'python-runner.mjs',
    precedenceTools: precedenceToolNames(),
  });
  const part = own.get('--part') ?? PYTHON_ANALYZER_NAME;
  if (!(part in UNEXPECTED_FAILURE_RULES)) {
    throw new Error(`--part must be one of: ${Object.keys(UNEXPECTED_FAILURE_RULES).join(', ')}`);
  }
  return {
    part,
    projectRoot,
    liveRoot: own.get('--live-root') ?? projectRoot,
    settings: fieldsOf(parseJson(own.get('--python-settings') ?? '{}')),
    policy: { ...policy, baselineMovesFile: own.get('--baseline-moves-file') },
  };
}

export function runPython(
  runnerArguments: readonly string[],
  { spawn }: { readonly spawn?: SpawnFunction | undefined } = {},
): RunnerReport {
  const { part, projectRoot, liveRoot, settings, policy } = parsePythonArguments(runnerArguments);
  const headPolicy = readHeadPolicyFile(process.env);
  const { layout, history } = headPolicy;
  const conventions = fieldsOf(headPolicy['conventions']);
  return reportWithEngineNotices(part, () =>
    analyzePythonSnapshot({
      part,
      projectRoot: realpathSync(projectRoot),
      liveRoot: realpathSync(liveRoot),
      settings,
      policy: { ...policy, conventions, layout, history, headPolicy },
      spawn,
    }),
  );
}

function main(runnerArguments: readonly string[]): void {
  const report = runPython(runnerArguments);
  process.stdout.write(`${JSON.stringify(report)}\n`);
}

const entry = { moduleFile: import.meta.filename, adapter: 'Python', main };
process.exitCode = runAdapterMain(entry, process) ?? process.exitCode;
