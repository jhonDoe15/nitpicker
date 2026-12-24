import { createHash } from 'node:crypto';
import { mkdirSync, realpathSync } from 'node:fs';
import { homedir } from 'node:os';
import path from 'node:path';
import { analyzerDeadlineMs } from '../../../shared/analyzer-timeouts/analyzer-timeouts.mts';
import { readWorkspace } from './execution/cargo-metadata.mts';
import { RUST_PARTS } from './rust-parts.mts';
import { RUST_ANALYZER_NAME } from '../catalog/rust-config.mts';
import { clippy } from './lint/clippy-run.mts';
import { lintFindings } from './lint/lint-findings.mts';
import { formatFindings, unformattedFiles } from './format/rustfmt-check.mts';
import { readRustSources } from './structure/rust-sources.mts';
import { rustStructureFindings } from './structure/rust-structure.mts';
import { globsMatcher } from '../../../shared/paths/glob.mts';
import { statedValueFindings } from '../../../shared/engine/stated-values/stated-values.mts';
import {
  engineFunctions,
  rustFunctionFindings,
  rustNearDuplicateFindings,
} from './structure/engine/engine-findings.mts';
import { rustRuleFindings } from './rules/engine-rules.mts';
import { buildSkipped } from './source-only/build-skipped.mts';
import { textOf, fieldOf } from '../../../shared/values/readers.mts';
import { containedPath } from '../../../shared/paths/contained-path.mts';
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
import { privateCacheFolder } from '../../../core/tooling/cache-folder/writable-folder.mts';

const TOOL_TIMEOUT_MS = 25 * 60 * 1000;
const HASH_LENGTH = 16;

type Outcome = { readonly findings: FindingRow[]; readonly failures: ToolFailure[] };

const SNAPSHOT_NAME = /^[a-z]+$/u;

function targetRoot(environment: Environment, { projectRoot, liveRoot }: Roots): string {
  const configured = environment['CARGO_TARGET_DIR'];
  if (configured !== undefined && configured !== '') {
    return path.join(path.resolve(projectRoot, configured), 'nitpicker');
  }
  const cache = environment['XDG_CACHE_HOME'] ?? path.join(homedir(), '.cache');
  const key = createHash('sha256').update(path.resolve(liveRoot)).digest('hex');
  const preferred = path.join(cache, 'nitpicker');
  const root = privateCacheFolder(preferred) ?? preferred;
  return path.join(root, 'cargo-target', key.slice(0, HASH_LENGTH));
}

type Roots = { readonly projectRoot: string; readonly liveRoot: string };

/**
 * The context of one snapshot run. Each snapshot (base, head) of a project has its own build
 * folder, reused from run to run so dependencies build once: under the project's CARGO_TARGET_DIR
 * when it sets one, else in nitpicker's cache. The base and the head never share one, because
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
  const root = targetRoot(environment, {
    projectRoot,
    liveRoot: policy.policyRoot ?? projectRoot,
  });
  const targetDirectory = containedPath(root, snapshot, {
    outside: (name) => `snapshot name ${name} leaves ${root}`,
  });
  mkdirSync(targetDirectory, { recursive: true, mode: 0o700 });
  return {
    projectRoot,
    environment,
    spawn,
    timeoutMs: analyzerDeadlineMs(environment) ?? TOOL_TIMEOUT_MS,
    targetDirectory,
    snapshot,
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
  { sources, failures }: Steps,
): FindingRow[] {
  const unformatted = attempt(() => unformattedFiles(context, workspace), failures) ?? [];
  const diagnostics: Diagnostic[] = attempt(() => clippy(context, workspace), failures) ?? [];
  return [
    ...formatFindings(unformatted),
    ...lintFindings(diagnostics, {
      projectRoot: context.projectRoot,
      sources: new Map(sources.map((source) => [source.path, source])),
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
    ...(functions === undefined
      ? []
      : rustNearDuplicateFindings(context, sources, { policy, functions })),
    ...statedValueFindings({
      projectRoot: context.projectRoot,
      files: sources
        .filter((source) => !source.test && !isExcluded(source.path))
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
  return [
    ...(workspace === undefined ? [] : cargoFindings(context, workspace, steps)),
    ...sourceFindings(context, steps),
  ];
}

function sourceOnly(context: RustContext, policy: RustPolicy, part: string): Outcome {
  const failures: ToolFailure[] = [];
  const steps = {
    sources: readRustSources(context.projectRoot, context.environment),
    policy,
    failures,
  };
  const findings = part === RUST_ANALYZER_NAME ? sourceFindings(context, steps) : [];
  return { findings: [buildSkipped(part), ...findings], failures };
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
  const workspace = attempt(() => readWorkspace(context), failures);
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
