import { GO_ANALYZER_COMMAND } from '../catalog/go-config.mts';
import { realpathSync } from 'node:fs';
import {
  splitRunnerOptions,
  toolErrorRow,
  withReportRoot,
} from '../../../core/tooling/runner-language/runner/runner-parts.mts';
import { GO_ANALYZER_NAME, GO_MUTATION_ANALYZER_NAME } from './go-analyzer.mts';
import { goRouteRule, readGoFindings } from './go-findings.mts';
import {
  applyFindingPolicy,
  describeError,
  parseSharedArguments,
  readHeadPolicyFile,
} from './typed/runner-readers.mts';
import { createGoContext, runGoSteps } from './go-steps.mts';
import { readMutationFindings } from './mutation/go-mutation.mts';
import { fieldOf, fieldsOf, parseJson, textOf } from '../../../shared/values/readers.mts';
import type { Environment } from '../../../shared/processes/environment.mts';
import type {
  FindingRow,
  GoContext,
  GoPolicy,
  GoSettings,
  Spawn,
  ToolFailure,
} from './go-types.mts';
import {
  TROUBLESHOOTING_ANCHORS,
  withTroubleshooting as untypedWithTroubleshooting,
} from '../../../shared/messages/troubleshooting.mts';
import { withInternalFrames } from '../../../shared/messages/crashes/internal-error.mts';

type GoOptions = {
  projectRoot: string;
  settings?: GoSettings;
  policy?: GoPolicy;
  environment?: Environment | undefined;
  spawn?: Spawn | undefined;
  part?: string;
};

const GO_OPTIONS = ['--go-settings', '--part', '--baseline-moves-file'];
const PARTS = [GO_ANALYZER_NAME, GO_MUTATION_ANALYZER_NAME];

const withTroubleshooting: (message: string, anchor: string | undefined) => string =
  untypedWithTroubleshooting;

const FIX_ANCHORS: ReadonlyMap<string, string> = new Map([
  ['go-missing', TROUBLESHOOTING_ANCHORS.goMissing],
  ['go-mod-tidy-failed', TROUBLESHOOTING_ANCHORS.goModuleFails],
  ['go-list-failed', TROUBLESHOOTING_ANCHORS.goModuleFails],
  ['go-env-failed', TROUBLESHOOTING_ANCHORS.goModuleFails],
  ['go-inspect-failed', TROUBLESHOOTING_ANCHORS.goModuleFails],
  ['go-vet-failed', TROUBLESHOOTING_ANCHORS.goVetOrTestFails],
  ['go-test-failed', TROUBLESHOOTING_ANCHORS.goVetOrTestFails],
  ['go-tool-install-failed', TROUBLESHOOTING_ANCHORS.goToolBuildFails],
  ['go-lint-build-failed', TROUBLESHOOTING_ANCHORS.goToolBuildFails],
  ['go-inspect-build-failed', TROUBLESHOOTING_ANCHORS.goToolBuildFails],
]);

function partToolError(failure: ToolFailure, part: string): FindingRow {
  const error = toolErrorRow(failure, part);
  return { ...error, message: withTroubleshooting(error.message, FIX_ANCHORS.get(error.rule)) };
}

function partFindings(context: GoContext, part: string, policy: GoPolicy) {
  return part === GO_MUTATION_ANALYZER_NAME
    ? readMutationFindings(context)
    : readGoFindings(context, policy);
}

export function analyzeGoSnapshot({
  projectRoot,
  settings = {},
  policy = {},
  environment,
  spawn,
  part = GO_ANALYZER_NAME,
}: GoOptions): { findings: FindingRow[] } {
  try {
    return {
      findings: withReportRoot(GO_ANALYZER_NAME, (reportRoot: string) => {
        const context = createGoContext({
          projectRoot,
          settings,
          policy,
          reportRoot,
          spawn,
          environment,
        });
        const failures = runGoSteps(context, part);
        if (failures.length > 0) {
          return failures.map((failure) => partToolError(failure, part));
        }
        return applyFindingPolicy(partFindings(context, part, policy), {
          ...policy,
          inventoryTool: part,
          routeRule: goRouteRule,
        });
      }),
    };
  } catch (error) {
    return {
      findings: [
        partToolError(
          {
            rule:
              typeof fieldOf(error, 'rule') === 'string'
                ? textOf(fieldOf(error, 'rule'))
                : 'go-failed',
            message: withInternalFrames(
              error instanceof Error ? error.message : String(error),
              error,
            ),
          },
          part,
        ),
      ],
    };
  }
}

function parseGoArguments(runnerArguments: readonly string[]): {
  projectRoot: string;
  settings: GoSettings;
  policy: GoPolicy;
  part: string;
} {
  const { own, shared } = splitRunnerOptions(runnerArguments, GO_OPTIONS);
  const { projectRoot, policy } = parseSharedArguments(shared, `nitpicker ${GO_ANALYZER_COMMAND}`);
  const part = own.get('--part') ?? GO_ANALYZER_NAME;
  if (!PARTS.includes(part)) {
    throw new Error(`--part must be one of: ${PARTS.join(', ')}`);
  }
  return {
    projectRoot,
    settings: fieldsOf(parseJson(own.get('--go-settings') ?? '{}')),
    policy: { ...policy, baselineMovesFile: own.get('--baseline-moves-file') },
    part,
  };
}

function runGo(
  runnerArguments: readonly string[],
  { environment }: { environment?: Environment | undefined } = {},
): { findings: FindingRow[] } {
  const { projectRoot, settings, policy, part } = parseGoArguments(runnerArguments);
  const { conventions, layout, testConsole, protocols } = readHeadPolicyFile(environment);
  return analyzeGoSnapshot({
    projectRoot: realpathSync(projectRoot),
    settings,
    policy: { ...policy, conventions, layout, testConsole, protocols },
    environment,
    part,
  });
}

export function runGoCli({
  commandArguments,
  stdout,
  stderr,
  environment,
}: {
  commandArguments: readonly string[];
  stdout: { write(text: string): unknown };
  stderr: { write(text: string): unknown };
  environment: Environment | undefined;
}): number {
  try {
    stdout.write(`${JSON.stringify(runGo(commandArguments, { environment }))}\n`);
    return 0;
  } catch (error) {
    stderr.write(`Go analyzer failed: ${withInternalFrames(describeError(error), error)}\n`);
    return 2;
  }
}
