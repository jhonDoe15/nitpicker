import { realpathSync } from 'node:fs';
import { analyzerDeadlineMs } from '../../../shared/analyzer-timeouts/analyzer-timeouts.mts';
import { readWorkspace } from './execution/cargo-metadata.mts';
import { hasPackages } from './execution/cargo-scope.mts';
import { inWorkspaceBuild, targetDirectoryOf } from './execution/target-directory.mts';
import { RUST_PARTS } from './rust-parts.mts';
import { RUST_ANALYZER_NAME } from '../catalog/rust-config.mts';
import { clippy } from './lint/clippy-run.mts';
import { lintFindings } from './lint/lint-findings.mts';
import { formatFindings, unformattedFiles } from './format/rustfmt-check.mts';
import { readRustSources } from './structure/rust-sources.mts';
import { rustStructureFindings } from './structure/rust-structure.mts';
import { globsMatcher } from '../../../shared/paths/glob.mts';
import { statedValueFindings } from '../../../shared/engine-checks/stated-values/stated-values.mts';
import {
  engineFunctions,
  rustFunctionFindings,
  rustUnitFindings,
} from './structure/engine/engine-findings.mts';
import { rustRuleFindings } from './rules/engine-rules.mts';
import { certainPlaces } from './rules/certain-results/certain-results.mts';
import { withoutDeadCode } from './rules/unused-items/reported-once.mts';
import { droppedErrorsOnce } from './rules/dropped-errors/reported-once.mts';
import { buildSkipped } from './source-only/build-skipped.mts';
import { textOf, fieldOf } from '../../../shared/values/readers.mts';
import type { Environment } from '../../../shared/processes/environment.mts';
import type {
  CargoWorkspace,
  Diagnostic,
  FindingRow,
  RustContext,
  RustPolicy,
  RustSource,
  Spawn,
  ToolFailure,
} from './rust-types.mts';

const TOOL_TIMEOUT_MS = 25 * 60 * 1000;
type Outcome = { readonly findings: FindingRow[]; readonly failures: ToolFailure[] };

const SNAPSHOT_NAME = /^[a-z]+$/u;

/**
 * The context of one snapshot run. Each snapshot (base, head) of a project has its own build
 * folder, reused from run to run so dependencies build once: under the project's CARGO_TARGET_DIR
 * when it sets one, else in nitpicker's cache. It is keyed by the live project, because the snapshot
 * of a comparison is a temporary checkout with a new path each time. The base and the head never share one, because
 * cargo would take the other snapshot's build of a workspace member for fresh and replay its
 * diagnostics.
 */
export function createRustContext({
  projectRoot: givenRoot,
  policy = {},
  environment: given,
  spawn,
}: {
  projectRoot: string;
  policy?: RustPolicy;
  environment?: Environment | undefined;
  spawn?: Spawn | undefined;
}): RustContext {
  const environment = given ?? {};
  const projectRoot = realpathSync(givenRoot);
  const snapshot = policy.snapshot ?? 'head';
  if (!SNAPSHOT_NAME.test(snapshot)) {
    throw new Error(`snapshot name ${snapshot} is not lower-case letters`);
  }
  const liveRoot = policy.liveRoot ?? projectRoot;
  return {
    projectRoot,
    environment,
    spawn,
    timeoutMs: analyzerDeadlineMs(environment) ?? TOOL_TIMEOUT_MS,
    targetDirectory: targetDirectoryOf(environment, { liveRoot, snapshot }),
    liveRoot,
    snapshot,
    ...(policy.nestedProjects === undefined ? {} : { nestedProjects: policy.nestedProjects }),
    ...(typeof policy['baselineRoot'] === 'string' ? { baselineRoot: policy['baselineRoot'] } : {}),
  };
}

function attempt<T>(step: () => T, failures: ToolFailure[]): T | undefined {
  try {
    return step();
  } catch (error) {
    failures.push({
      rule: textOf(fieldOf(error, 'rule') ?? 'rust-failed'),
      message: error instanceof Error ? error.message : String(error),
    });
    return undefined;
  }
}

type Steps = {
  readonly sources: readonly RustSource[];
  readonly policy: RustPolicy;
  readonly failures: ToolFailure[];
};

function cargoFindings(
  context: RustContext,
  workspace: CargoWorkspace,
  { sources, failures, found }: Steps & { readonly found: readonly FindingRow[] },
): FindingRow[] {
  const unformatted = attempt(() => unformattedFiles(context, workspace), failures) ?? [];
  const diagnostics: Diagnostic[] =
    attempt(() => clippy(inWorkspaceBuild(context, workspace), workspace), failures) ?? [];
  return [
    ...formatFindings(unformatted),
    ...lintFindings(diagnostics, {
      projectRoot: context.projectRoot,
      sources: new Map(sources.map((source) => [source.path, source])),
      certain: certainPlaces(found),
    }),
  ];
}

function engineFindings(
  context: RustContext,
  sources: readonly RustSource[],
  policy: RustPolicy,
): FindingRow[] {
  const functions = engineFunctions(context, sources);
  const isExcluded = globsMatcher(policy.exclude);
  return [
    ...rustFunctionFindings(context, functions),
    ...(functions === undefined ? [] : rustUnitFindings(context, sources, { policy, functions })),
    ...statedValueFindings({
      projectRoot: context.projectRoot,
      files: sources
        .filter((source) => !(source.test || isExcluded(source.path)))
        .map((source) => source.path),
      environment: context.environment,
      analyzerName: 'structure',
      exceptions: policy.exceptions,
    }),
  ];
}

function sourceFindings(context: RustContext, { sources, policy, failures }: Steps): FindingRow[] {
  return [
    ...rustStructureFindings(sources, policy),
    ...(attempt(() => engineFindings(context, sources, policy), failures) ?? []),
    ...(attempt(() => rustRuleFindings(context, sources, { policy }), failures) ?? []),
  ];
}

function snapshotFindings(
  context: RustContext,
  workspace: CargoWorkspace | undefined,
  steps: Steps,
): FindingRow[] {
  const found = sourceFindings(context, steps);
  const built =
    workspace === undefined ? [] : cargoFindings(context, workspace, { ...steps, found });
  return droppedErrorsOnce(built, withoutDeadCode(found, built));
}

function sourceOnly(context: RustContext, policy: RustPolicy, part: string): Outcome {
  const failures: ToolFailure[] = [];
  const steps = {
    sources: readRustSources(context.projectRoot, context.environment),
    policy,
    failures,
  };
  const findings =
    part === RUST_ANALYZER_NAME ? droppedErrorsOnce([], sourceFindings(context, steps)) : [];
  return { findings: [buildSkipped(part), ...findings], failures };
}

function workspaceToCheck(
  context: RustContext,
  failures: ToolFailure[],
): CargoWorkspace | undefined {
  const workspace = attempt(() => readWorkspace(context), failures);
  return workspace !== undefined && hasPackages(context, workspace) ? workspace : undefined;
}

/**
 * Runs one part of the Rust analysis on one snapshot: the build, format, lint and file-limit steps
 * (`rust`), or one of the test, mutation and dependency parts. A failed step is a tool error; the
 * steps that read only the files (the file limits and the Rust rules) run even when cargo cannot
 * load the project. With `"disable": ["build"]` no cargo step runs and each part leaves a note.
 */
export function runRustSteps(
  context: RustContext,
  policy: RustPolicy = {},
  part = RUST_ANALYZER_NAME,
): Outcome {
  const run = RUST_PARTS[part];
  if (run === undefined && part !== RUST_ANALYZER_NAME) {
    throw new Error(`No Rust analyzer part is named ${part}`);
  }
  if (policy['buildOff'] === true) {
    return sourceOnly(context, policy, part);
  }
  const failures: ToolFailure[] = [];
  const workspace = workspaceToCheck(context, failures);
  if (run === undefined) {
    const steps = {
      sources: readRustSources(context.projectRoot, context.environment),
      policy,
      failures,
    };
    return { findings: snapshotFindings(context, workspace, steps), failures };
  }
  if (workspace === undefined) {
    return { findings: [], failures };
  }
  return { findings: attempt(() => run(context, workspace, policy), failures) ?? [], failures };
}
