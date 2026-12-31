import { realpathSync } from 'node:fs';
import { parseRunnerArguments } from '../../../core/tooling/runner-arguments.mts';
import { parseJsonTexts } from '../../../core/tooling/runner-options/json-options.mts';
import { precedenceToolNames } from '../../../core/tooling/runner-language/precedence-tools.mts';
import { applyFindingPolicy } from '../../../shared/findings/finding-policy.mts';
import { sharedRouteRule } from '../../../shared/exceptions/routes.mts';
import { describeError } from '../../../shared/messages/error-chain.mts';
import { textOf } from '../../../shared/values/readers.mts';
import { toolErrorRow } from '../../../core/tooling/runner-language/runner/runner-parts.mts';
import { reportWithEngineNotices } from '../../../shared/engine/notices/notice-scope.mts';
import { withInternalFrames } from '../../../shared/messages/crashes/internal-error.mts';
import {
  CARGO_DENY_TOOL,
  LIVE_ROOT_OPTION,
  NESTED_PROJECTS_OPTION,
  RUST_ANALYZER_COMMAND,
  RUST_ANALYZER_NAME,
  RUST_DEPENDENCIES_ANALYZER_NAME,
  RUST_LINT_TOOLS,
  RUST_PART_NAMES,
} from '../catalog/rust-config.mts';
import { canReuseBuild } from './execution/build-folders/reusable-build.mts';
import { withLeasedFolder } from './execution/build-folders/leased-folder.mts';
import { createRustContext, runRustSteps } from './rust-steps.mts';
import type { Environment } from '../../../shared/processes/environment.mts';
import type { FindingRow, RustContext, RustPolicy, Spawn } from './rust-types.mts';

type Output = { write(text: string): unknown };

const PART_OPTION = '--part';
const OWN_ROUTE_TOOLS = [...RUST_LINT_TOOLS, CARGO_DENY_TOOL];

function rustRouteRule(finding: { tool: string; rule: string }): string | undefined {
  return OWN_ROUTE_TOOLS.includes(finding.tool)
    ? `${finding.tool}/${finding.rule}`
    : sharedRouteRule(finding);
}

type Given = Parameters<typeof createRustContext>[0] & { readonly policy: RustPolicy };

function buildContext(given: Given, part: string): RustContext {
  const context = createRustContext(given);
  const compilesNothing =
    given.policy['buildOff'] === true || part === RUST_DEPENDENCIES_ANALYZER_NAME;
  return compilesNothing || canReuseBuild(context)
    ? context
    : createRustContext({ ...given, policy: { ...given.policy, liveRoot: undefined } });
}

/**
 * Analyzes one snapshot. The findings of the steps that ran stay beside the tool errors of the
 * steps that failed, so a project cargo cannot load still gets its source-only findings.
 */
export function analyzeRustSnapshot({
  projectRoot,
  policy = {},
  environment,
  spawn,
  part = RUST_ANALYZER_NAME,
}: {
  projectRoot: string;
  policy?: RustPolicy;
  environment?: Environment | undefined;
  spawn?: Spawn | undefined;
  part?: string | undefined;
}): { findings: FindingRow[] } {
  const context = buildContext({ projectRoot, policy, environment, spawn }, part);
  const { findings, failures } = withLeasedFolder(
    context.targetDirectory,
    part,
    (targetDirectory) => runRustSteps({ ...context, targetDirectory }, policy, part),
  );
  const kept = applyFindingPolicy(findings, {
    exclude: policy.exclude ?? [],
    exceptions: policy.exceptions ?? [],
    legacyInventory:
      typeof policy['legacyInventory'] === 'string' ? policy['legacyInventory'] : undefined,
    policyRoot: policy.policyRoot,
    baselineRoot: typeof policy['baselineRoot'] === 'string' ? policy['baselineRoot'] : undefined,
    snapshot: policy.snapshot ?? 'head',
    inventoryTool: part,
    routeRule: rustRouteRule,
  });
  return {
    findings: [
      ...kept.map((finding) => ({ ...finding })),
      ...failures.map((failure) => toolErrorRow(failure, part)),
    ],
  };
}

function partOf(commandArguments: readonly string[]): { part: string; rest: string[] } {
  const at = commandArguments.indexOf(PART_OPTION);
  if (at === -1) {
    return { part: RUST_ANALYZER_NAME, rest: [...commandArguments] };
  }
  const part = commandArguments[at + 1] ?? '';
  if (!RUST_PART_NAMES.includes(part)) {
    throw new Error(`${PART_OPTION} must be one of: ${RUST_PART_NAMES.join(', ')}`);
  }
  return { part, rest: commandArguments.toSpliced(at, 2) };
}

function nestedProjectsOf(commandArguments: readonly string[]): {
  nestedProjects: string[] | undefined;
  rest: string[];
} {
  const at = commandArguments.indexOf(NESTED_PROJECTS_OPTION);
  return at === -1
    ? { nestedProjects: undefined, rest: [...commandArguments] }
    : {
        nestedProjects: parseJsonTexts(commandArguments[at + 1], NESTED_PROJECTS_OPTION),
        rest: commandArguments.toSpliced(at, 2),
      };
}

function liveRootOf(commandArguments: readonly string[]): {
  liveRoot: string | undefined;
  rest: string[];
} {
  const at = commandArguments.indexOf(LIVE_ROOT_OPTION);
  return at === -1
    ? { liveRoot: undefined, rest: [...commandArguments] }
    : { liveRoot: textOf(commandArguments[at + 1]), rest: commandArguments.toSpliced(at, 2) };
}

function parseRustArguments(commandArguments: readonly string[]): {
  projectRoot: string;
  policy: RustPolicy;
  part: string;
} {
  const { nestedProjects, rest: own } = nestedProjectsOf(commandArguments);
  const { liveRoot, rest: shared } = liveRootOf(own);
  const { part, rest } = partOf(shared);
  const { projectRoot, policy } = parseRunnerArguments(rest, {
    runner: `nitpicker ${RUST_ANALYZER_COMMAND}`,
    precedenceTools: precedenceToolNames(),
  });
  return {
    projectRoot: realpathSync(textOf(projectRoot)),
    policy: { ...policy, nestedProjects, liveRoot },
    part,
  };
}

export function runRustCli({
  commandArguments,
  stdout,
  stderr,
  environment,
}: {
  commandArguments: readonly string[];
  stdout: Output;
  stderr: Output;
  environment: Environment | undefined;
}): number {
  try {
    const { projectRoot, policy, part } = parseRustArguments(commandArguments);
    const result = reportWithEngineNotices(() =>
      analyzeRustSnapshot({ projectRoot, policy, environment, part }),
    );
    stdout.write(`${JSON.stringify(result)}\n`);
    return 0;
  } catch (error) {
    stderr.write(`Rust analyzer failed: ${withInternalFrames(describeError(error), error)}\n`);
    return 2;
  }
}
