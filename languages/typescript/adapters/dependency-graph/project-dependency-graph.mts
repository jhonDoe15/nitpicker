import { createHash, randomBytes } from 'node:crypto';
import { engineEnvironment } from '../../../../shared/engine/engine-environment.config.mts';
import { unlinkSync, writeFileSync } from 'node:fs';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { buildOnceAsync } from '../../../../core/tooling/build-once/build-once-async.mts';
import { SHARED_BUILD_DIRECTORY_ENVIRONMENT } from '../../../../core/tooling/build-once/build-once.mts';
import { toolBinaryPath } from '../typed/tooling.mts';
import {
  ARCHITECTURE_CONFIG,
  dependencyGraphTsconfig,
} from '../../preset/dependency-graph/cruise.mts';
import { readLayout } from '../../preset/head-policy.mts';
import { revivedExpression } from '../../preset/project-tools/config-values.mts';
import { linkPolicyFile } from '../../../../core/tooling/policy-links.mts';
import {
  inTemporaryFolder,
  trackTemporaryPath,
  untrackTemporaryPath,
} from '../../../../core/tooling/temporary-files.mts';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { insideFolder } from '../../../../shared/paths/contained-path.mts';
import { fieldsOf, textOf } from '../../../../shared/values/readers.mts';
import { policyPath } from '../static-checks/policy/policy-path.mts';
import {
  type GraphLayer,
  projectExcludePaths,
} from './project-config/dependency-cruiser-layers.mts';
import { projectGraphLayer } from './project-config/graph-layer.mts';
import type { GraphEntryRequest } from './cruiser/cruiser-process.mts';
import {
  FRESH_MODULES_VARIABLE,
  configModuleUrl,
} from '../../../../shared/processes/run-hosts/fresh-modules.mts';
import { type GraphHost, builtGraphText } from './shared-graph/graph-build.mts';
import { readGraph, readReport, writeChecks } from './engine-graph/graph-checks.mts';

const GRAPH_KEY_LENGTH = 32;
const GRAPH_FOLDER = 'nitpicker-checked-graph-';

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

export type DependencyGraphRequest = {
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
  readonly liveProjectRoot: string;
  readonly projectLayer: GraphLayer | undefined;
  readonly patterns: readonly string[];
  readonly includeOnly: string | undefined;
  readonly policyConfig: string;
  readonly policyTypeScriptConfig: string;
  readonly exclusion: string;
  readonly tool: string;
};

const TOOL = 'dependency-cruiser';

const SUFFIX_BYTES = 6;
const TSCONFIG_NAME = 'tsconfig.quality.json';
const LAYERS_MODULE = checkoutModuleUrl(
  pathToFileURL(path.join(import.meta.dirname, 'project-config', 'dependency-cruiser-layers.mjs')),
).href;

type Checked = { readonly folder: string; readonly told: unknown };

async function checkedGraph<Result>(
  request: DependencyGraphRequest,
  host: GraphHost | undefined,
  read: (checked: Checked) => Result | Promise<Result>,
): Promise<Result> {
  const cruise = cruiseSpecification(request);
  const key = graphKey(cruise);
  async function checked(folder: string): Promise<Checked> {
    const text = await buildOnceAsync(key, () => runCruise(cruise, folder, host));
    return { folder, told: parsedAnswer(text) };
  }
  const shared = engineEnvironment()[SHARED_BUILD_DIRECTORY_ENVIRONMENT];
  if (!shared) {
    return inTemporaryFolder(GRAPH_FOLDER, async (folder) => read(await checked(folder)));
  }
  const folder = insideFolder(shared, key, 'the graph folder');
  await mkdir(folder, { recursive: true });
  return read(await checked(folder));
}

/** What the analyzer reports of the graph: a report as the engine writes it. */
export function loadGraphReport(
  request: DependencyGraphRequest,
  analyzer: string,
  host?: GraphHost,
): Promise<string> {
  return checkedGraph(request, host, ({ folder, told }) => readReport(folder, told, analyzer));
}

export function loadDependencyGraph(
  request: DependencyGraphRequest,
  host?: GraphHost,
): Promise<CruiseReport> {
  return checkedGraph(request, host, ({ folder }) => lastGraph(folder));
}

function keepingLast(): (folder: string) => CruiseReport {
  let last: { readonly folder: string; readonly report: CruiseReport } | undefined;
  return (folder) => {
    if (last?.folder !== folder) {
      last = { folder, report: fieldsOf(readGraph(folder)) };
    }
    return last.report;
  };
}

const lastGraph = keepingLast();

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
    liveProjectRoot: liveProjectRoot ?? projectRoot,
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
  return createHash('sha256')
    .update(JSON.stringify(identity))
    .digest('hex')
    .slice(0, GRAPH_KEY_LENGTH);
}

async function runCruise(
  cruise: Cruise,
  folder: string,
  host: GraphHost | undefined,
): Promise<string> {
  const wrapper = installWrapperConfig(cruise);
  try {
    const checks = writeChecks(folder, cruise);
    return await builtGraphText({ ...entryRequest(cruise, wrapper.path), checks }, host);
  } finally {
    wrapper.remove();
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
    writeFileSync(wrapperPath, wrapperSource(cruise, typeScriptConfig.targetPath, suffix), {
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

function layeredImports({ policyConfig, projectLayer }: Cruise, suffix: string): string[] {
  const policy = `import policy from ${JSON.stringify(configModuleUrl(policyConfig, { [FRESH_MODULES_VARIABLE]: suffix }))};`;
  if (projectLayer === undefined) {
    return [policy, 'const config = policy;'];
  }
  return [
    policy,
    `import { layeredDependencyCruiserConfig } from ${JSON.stringify(LAYERS_MODULE)};`,
    `const config = layeredDependencyCruiserConfig(policy, ${revivedExpression(projectLayer)});`,
  ];
}

function wrapperSource(cruise: Cruise, typeScriptConfig: string, suffix: string): string {
  return [
    ...layeredImports(cruise, suffix),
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

function parsedAnswer(text: string): unknown {
  try {
    const answer: unknown = JSON.parse(text);
    return answer;
  } catch (error) {
    throw new Error('dependency-cruiser did not produce valid JSON', { cause: error });
  }
}
