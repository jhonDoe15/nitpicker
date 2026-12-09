import { realpathSync } from 'node:fs';
import { parseRunnerArguments } from '../../../core/tooling/runner-arguments.mts';
import { precedenceToolNames } from '../../java/catalog/gradle-presets.mts';
import { applyFindingPolicy } from '../../../shared/findings/finding-policy.mts';
import { sharedRouteRule } from '../../../shared/exceptions/routes.mts';
import { describeError } from '../../../shared/messages/error-chain.mts';
import { withInternalFrames } from '../../../shared/messages/crashes/internal-error.mts';
import {
  RUST_ANALYZER_COMMAND,
  RUST_ANALYZER_NAME,
  RUST_LINT_TOOLS,
} from '../catalog/rust-config.mts';
import { createRustContext, runRustSteps } from './rust-steps.mts';
import type { Environment } from '../../../shared/processes/environment.mts';
import type { FindingRow, RustPolicy, Spawn, ToolFailure } from './rust-types.mts';

type Output = { write(text: string): unknown };

function rustRouteRule(finding: { tool: string; rule: string }): string | undefined {
  return RUST_LINT_TOOLS.includes(finding.tool)
    ? `${finding.tool}/${finding.rule}`
    : sharedRouteRule(finding);
}

function toolError({ rule, message }: ToolFailure): FindingRow {
  return {
    tool: RUST_ANALYZER_NAME,
    rule,
    path: '.',
    identity: rule,
    message,
    classification: 'tool-error',
  };
}

export function analyzeRustSnapshot({
  projectRoot,
  policy = {},
  environment,
  spawn,
}: {
  projectRoot: string;
  policy?: RustPolicy;
  environment?: Environment | undefined;
  spawn?: Spawn | undefined;
}): { findings: FindingRow[] } {
  const context = createRustContext({ projectRoot, policy, environment, spawn });
  const { findings, failures } = runRustSteps(context, policy);
  if (failures.length > 0) {
    return { findings: failures.map(toolError) };
  }
  const kept = applyFindingPolicy(findings, {
    exclude: policy.exclude ?? [],
    exceptions: policy.exceptions ?? [],
    legacyInventory:
      typeof policy['legacyInventory'] === 'string' ? policy['legacyInventory'] : undefined,
    policyRoot: policy.policyRoot,
    baselineRoot: typeof policy['baselineRoot'] === 'string' ? policy['baselineRoot'] : undefined,
    snapshot: policy.snapshot ?? 'head',
    inventoryTool: RUST_ANALYZER_NAME,
    routeRule: rustRouteRule,
  });
  return { findings: kept.map((finding) => ({ ...finding })) };
}

function parseRustArguments(commandArguments: readonly string[]): {
  projectRoot: string;
  policy: RustPolicy;
} {
  const { projectRoot, policy } = parseRunnerArguments(commandArguments, {
    runner: `nitpicker ${RUST_ANALYZER_COMMAND}`,
    precedenceTools: precedenceToolNames(),
  });
  if (projectRoot === undefined) {
    throw new Error(`nitpicker ${RUST_ANALYZER_COMMAND} needs --project-root`);
  }
  return {
    projectRoot: realpathSync(projectRoot),
    policy,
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
    const { projectRoot, policy } = parseRustArguments(commandArguments);
    stdout.write(`${JSON.stringify(analyzeRustSnapshot({ projectRoot, policy, environment }))}\n`);
    return 0;
  } catch (error) {
    stderr.write(`Rust analyzer failed: ${withInternalFrames(describeError(error), error)}\n`);
    return 2;
  }
}
