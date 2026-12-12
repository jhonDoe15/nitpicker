import { createHash, randomBytes } from 'node:crypto';
import { unlinkSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import {
  buildOnce as untypedBuildOnce,
  TransientBuildError,
} from '../../../../core/tooling/build-once/build-once.mts';
import {
  linkPolicyFile,
  spawnSyncWithOutputFile,
  toolBinaryPath,
  trackTemporaryPath,
  untrackTemporaryPath,
} from '../typed/tooling.mts';
import {
  ARCHITECTURE_CONFIG,
  dependencyGraphTsconfig,
} from '../../preset/dependency-graph/cruise.mts';
import { readLayout } from '../../preset/head-policy.mts';
import { revivedExpression as untypedRevivedExpression } from '../../preset/project-tools/config-values.mts';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { fieldOf, listOf, textOf } from '../../../../shared/values/readers.mts';
import { policyPath } from '../static-checks/shared.mts';
import {
  type GraphLayer,
  projectExcludePaths,
} from './project-config/dependency-cruiser-layers.mts';
import { projectGraphLayer } from './project-config/graph-layer.mts';
import { TOOL_RUN_CEILING_MS } from '../../../../shared/processes/deadlines.mts';
import type { SpawnSyncReturns } from 'node:child_process';
import { describeProcessEnd } from '../../../../shared/processes/process-failure.mts';
import { MAX_GRAPH_OUTPUT_BYTES } from './shared-graph/compact-graph.mts';
import {
  type GraphEntryRequest,
  reportSkippedFiles,
  withGraphRequest,
} from './shared-graph/cruiser-process.mts';

export type CruiseViolation = {
  readonly rule?: unknown;
  readonly from?: unknown;
  readonly to?: unknown;
  readonly type?: unknown;
  readonly cycle?: unknown;
  readonly via?: unknown;
};

export type CruiseSummary = {
  readonly violations?: unknown;
  readonly ruleSetUsed?: {
    readonly forbidden?: readonly unknown[];
    readonly required?: readonly unknown[];
  };
};

export type CruiseReport = { readonly summary?: CruiseSummary; readonly modules?: unknown };

type DependencyGraphRequest = {
  readonly projectRoot: string;
  readonly policyRoot: string;
  readonly liveProjectRoot?: string;
  readonly patterns: readonly string[];
  readonly exclude: string | undefined;
  readonly includeOnly?: string | undefined;
  readonly configRelativePath?: string;
  readonly reportsConfigErrors?: unknown;
};

type Cruise = {
  readonly projectRoot: string;
  readonly projectLayer: GraphLayer | undefined;
  readonly patterns: readonly string[];
  readonly includeOnly: string | undefined;
  readonly policyConfig: string;
  readonly policyTypeScriptConfig: string;
  readonly exclusion: string;
  readonly tool: string;
};

const TOOL = 'dependency-cruiser';
const buildOnce: (key: string, build: () => string) => string = untypedBuildOnce;
const revivedExpression: (value: unknown) => string = untypedRevivedExpression;

const SUFFIX_BYTES = 6;
const TSCONFIG_NAME = 'tsconfig.quality.json';
const LAYERS_MODULE = checkoutModuleUrl(
  pathToFileURL(path.join(import.meta.dirname, 'project-config', 'dependency-cruiser-layers.mjs')),
).href;

export function loadDependencyGraph(request: DependencyGraphRequest): CruiseReport {
  const cruise = cruiseSpecification(request);
  const text = buildOnce(graphKey(cruise), () => runCruise(cruise));
  return parseGraph(text);
}

function cruiseSpecification({
  projectRoot,
  policyRoot,
  liveProjectRoot,
  patterns,
  exclude,
  includeOnly,
  configRelativePath = ARCHITECTURE_CONFIG,
  reportsConfigErrors,
}: DependencyGraphRequest): Cruise {
  const projectLayer = projectGraphLayer({ reportsConfigErrors });
  const requested = [exclude, ...projectExcludePaths(projectLayer)].filter(
    (pattern) => pattern !== undefined && textOf(pattern).length > 0,
  );
  return {
    projectRoot,
    projectLayer,
    patterns,
    includeOnly,
    policyConfig: policyPath(policyRoot, configRelativePath),
    policyTypeScriptConfig: policyPath(
      policyRoot,
      path.posix.join(path.posix.dirname(configRelativePath), TSCONFIG_NAME),
    ),
    exclusion: graphExclusion(
      requested.length === 0 ? undefined : requested.join('|'),
      readLayout().excludePattern,
    ),
    tool: toolBinaryPath(TOOL, {
      ...(liveProjectRoot === undefined ? {} : { projectRoot: liveProjectRoot }),
      bin: 'bin/dependency-cruise.mjs',
    }),
  };
}

function graphExclusion(requested: string | undefined, layoutPattern: string | undefined): string {
  const layoutAlreadyIncluded = layoutPattern !== undefined && requested?.includes(layoutPattern);
  return [requested, layoutAlreadyIncluded ? undefined : layoutPattern]
    .filter((pattern) => pattern !== undefined)
    .join('|');
}

function graphKey(cruise: Cruise): string {
  const { projectRoot, patterns, includeOnly, policyConfig, policyTypeScriptConfig } = cruise;
  const identity = [
    projectRoot,
    patterns,
    includeOnly,
    policyConfig,
    policyTypeScriptConfig,
    cruise.exclusion,
    cruise.tool,
    cruise.projectLayer,
  ];
  return createHash('sha256').update(JSON.stringify(identity)).digest('hex').slice(0, 32);
}

function spawnEntry(cruise: Cruise, spawnArguments: string[]) {
  return spawnSyncWithOutputFile(process.execPath, spawnArguments, {
    cwd: cruise.projectRoot,
    encoding: 'utf8',
    maxBuffer: MAX_GRAPH_OUTPUT_BYTES,
    timeout: TOOL_RUN_CEILING_MS,
  });
}

function runCruise(cruise: Cruise): string {
  const wrapper = installWrapperConfig(cruise);
  try {
    const result = withGraphRequest(entryRequest(cruise, wrapper.path), (spawnArguments) =>
      spawnEntry(cruise, spawnArguments),
    );
    assertCruised(result);
    reportSkippedFiles(
      result.stderr,
      () => listOf(fieldOf(JSON.parse(result.stdout), 'modules')).length,
    );
    return result.stdout;
  } finally {
    wrapper.remove();
  }
}

function assertCruised(result: SpawnSyncReturns<string>): void {
  if (result.error !== undefined) {
    throw result.error;
  }
  if (typeof result.signal === 'string') {
    throw new TransientBuildError(describeProcessEnd(TOOL, result));
  }
  if (
    !(result.status === 0 || result.status === 1) ||
    (result.status === 1 && 'error' in parseJson(result.stdout))
  ) {
    throw new Error(describeProcessEnd(TOOL, result));
  }
}

function parseJson(text: string): { readonly value: unknown } | { readonly error: unknown } {
  try {
    const value: unknown = JSON.parse(text);
    return { value };
  } catch (error) {
    return { error };
  }
}

function entryRequest(cruise: Cruise, wrapperConfig: string): GraphEntryRequest {
  return {
    cruiser: path.dirname(path.dirname(cruise.tool)),
    projectRoot: cruise.projectRoot,
    patterns: cruise.patterns,
    config: wrapperConfig,
    exclude: cruise.exclusion.length > 0 ? cruise.exclusion : undefined,
    includeOnly: cruise.includeOnly,
  };
}

function installWrapperConfig(cruise: Cruise): { readonly path: string; remove(): void } {
  const suffix = `${String(process.pid)}-${randomBytes(SUFFIX_BYTES).toString('hex')}`;
  const wrapperPath = path.join(
    cruise.projectRoot,
    `.nitpicker-diff-dependency-cruiser-${suffix}.config.mjs`,
  );
  const typeScriptConfig = linkPolicyFile(
    cruise.policyTypeScriptConfig,
    path.join(cruise.projectRoot, `.nitpicker-diff-tsconfig-${suffix}.json`),
    dependencyGraphTsconfig(readLayout()),
  );
  trackTemporaryPath(wrapperPath);
  try {
    writeFileSync(wrapperPath, wrapperSource(cruise, typeScriptConfig.targetPath), {
      flag: 'wx',
    });
  } catch (error) {
    typeScriptConfig.remove();
    throw error;
  }
  return {
    path: wrapperPath,
    remove() {
      unlinkSync(wrapperPath);
      untrackTemporaryPath(wrapperPath);
      typeScriptConfig.remove();
    },
  };
}

function layeredImports({ policyConfig, projectLayer }: Cruise): string[] {
  const policy = `import policy from ${JSON.stringify(pathToFileURL(policyConfig).href)};`;
  if (projectLayer === undefined) {
    return [policy, 'const config = policy;'];
  }
  return [
    policy,
    `import { layeredDependencyCruiserConfig } from ${JSON.stringify(LAYERS_MODULE)};`,
    `const config = layeredDependencyCruiserConfig(policy, ${revivedExpression(projectLayer)});`,
  ];
}

function wrapperSource(cruise: Cruise, typeScriptConfig: string): string {
  return [
    ...layeredImports(cruise),
    'export default {',
    '  ...config,',
    '  options: {',
    '    ...config.options,',
    `    tsConfig: { ...config.options?.tsConfig, fileName: ${JSON.stringify(typeScriptConfig)} },`,
    '  },',
    '};',
    '',
  ].join('\n');
}

function isCruiseReport(value: unknown): value is CruiseReport {
  return typeof value === 'object' && value !== null;
}

function parseGraph(text: string): CruiseReport {
  try {
    const report: unknown = JSON.parse(text);
    return isCruiseReport(report) ? report : {};
  } catch (error) {
    throw new Error('dependency-cruiser did not produce valid JSON', { cause: error });
  }
}
