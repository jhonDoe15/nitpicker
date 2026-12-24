import type { SpawnSyncReturns } from 'node:child_process';
import { PACKAGE_ROOT } from '../../../../../core/tooling/tool-resolution.mts';
import type { CruiseReport } from '../../dependency-graph/project-dependency-graph.mts';
import { loadProjectModules } from '../../dependency-graph/shared-graph/project-modules.mts';
import { existingRoots } from '../../typed/static-checks.mts';
import { spawnSyncWithOutputFile, toolBinaryPath, toolNameForPath } from '../../typed/tooling.mts';
import type { Layout } from '../../typed/head-policy.mts';
import type { NodeToolResult } from '../../static-checks/shared.mts';
import type { QualityAreaOptions } from '../typed/area-types.mts';
import { pathToFileURL } from 'node:url';
import path from 'node:path';
import { lstatSync } from 'node:fs';
import { TOOL_RUN_CEILING_MS } from '../../../../../shared/processes/deadlines.mts';
import { describeProcessEnd } from '../../../../../shared/processes/process-failure.mts';
import { checkoutModulePath } from '../../../../../shared/paths/checkout-module.mts';

type NodeToolSpawn = {
  readonly options: QualityAreaOptions;
  readonly relativeToolPath?: string | undefined;
  readonly absoluteToolPath?: string | undefined;
  readonly arguments_: readonly string[];
  readonly nodeArguments?: readonly string[];
  readonly nodeOptions?: readonly string[] | undefined;
  readonly cwd?: string;
  readonly environment?: Readonly<Record<string, string>>;
};

type NodeToolInvocation = NodeToolSpawn & {
  readonly acceptedStatuses: readonly NodeToolResult['status'][];
};

const MAX_OUTPUT_BYTES = 100 * 1024 * 1024;
const policyModulePath: (file: string) => string = checkoutModulePath;

export const TRUSTED_TOOL_ROOT: string = PACKAGE_ROOT;

export function runDependencyCruiser(
  options: QualityAreaOptions,
  layout: Layout,
): Promise<CruiseReport> {
  return loadProjectModules({
    projectRoot: options.projectRoot,
    policyRoot: options.policyRoot,
    liveProjectRoot: options.liveProjectRoot,
    patterns: existingRoots(options.projectRoot, layout.graphRoots),
  });
}

export function runNodeTool({
  acceptedStatuses,
  ...invocation
}: NodeToolInvocation): SpawnSyncReturns<string> {
  const result = spawnNodeTool(invocation);
  if (!acceptedStatuses.includes(result.status)) {
    throw new Error(describeProcessEnd(invocation.options.kind, result));
  }
  return result;
}

function nodeToolPaths(
  options: QualityAreaOptions,
  {
    relativeToolPath,
    absoluteToolPath,
  }: Pick<NodeToolSpawn, 'relativeToolPath' | 'absoluteToolPath'>,
): string[] {
  if (absoluteToolPath !== undefined) {
    return [policyModulePath(absoluteToolPath)];
  }
  if (relativeToolPath === undefined) {
    return [];
  }
  const name = toolNameForPath(relativeToolPath);
  const bin = relativeToolPath.slice(name.length + 1);
  return [toolBinaryPath(name, { projectRoot: options.liveProjectRoot, bin })];
}

function withNodeOptions(
  env: NodeJS.ProcessEnv,
  nodeOptions: readonly string[],
): NodeJS.ProcessEnv {
  return nodeOptions.length === 0
    ? env
    : { ...env, NODE_OPTIONS: [env['NODE_OPTIONS'] ?? '', ...nodeOptions].join(' ').trim() };
}

export function spawnNodeTool({
  options,
  relativeToolPath,
  absoluteToolPath,
  arguments_: argumentList,
  nodeArguments = [],
  nodeOptions = [],
  cwd = options.projectRoot,
  environment = {},
}: NodeToolSpawn): SpawnSyncReturns<string> {
  const toolPaths = nodeToolPaths(options, { relativeToolPath, absoluteToolPath });
  const result = spawnSyncWithOutputFile(
    process.execPath,
    [...nodeArguments, ...toolPaths, ...argumentList],
    {
      cwd,
      env: withNodeOptions({ ...process.env, ...environment }, nodeOptions),
      encoding: 'utf8',
      maxBuffer: MAX_OUTPUT_BYTES,
      timeout: TOOL_RUN_CEILING_MS,
    },
  );
  if (result.error !== undefined) {
    throw result.error;
  }
  return result;
}

export async function importPolicyModule(
  options: Pick<QualityAreaOptions, 'policyRoot'>,
  relativePath: string,
  suffix = '',
): Promise<unknown> {
  const loaded: unknown = await import(
    `${pathToFileURL(policyModulePath(path.join(options.policyRoot, relativePath))).href}${suffix}`
  );
  return loaded;
}

export function policyFile(policyRoot: string, relativePath: unknown): string {
  if (
    typeof relativePath !== 'string' ||
    relativePath.length === 0 ||
    path.isAbsolute(relativePath)
  ) {
    throw new TypeError('Mutation companion config must be a relative path');
  }
  const filePath = path.resolve(policyRoot, relativePath);
  const relativeToPolicy = path.relative(policyRoot, filePath);
  if (
    relativeToPolicy === '..' ||
    relativeToPolicy.startsWith(`..${path.sep}`) ||
    path.isAbsolute(relativeToPolicy) ||
    !lstatSync(filePath).isFile()
  ) {
    throw new Error(`Mutation companion config must stay within the policy root: ${relativePath}`);
  }
  return filePath;
}

export function relativeProjectPath(projectRoot: string, filePath: string): string {
  return path.relative(projectRoot, filePath).replaceAll('\\', '/');
}

export function parseReportJson(text: string): unknown {
  try {
    const report: unknown = JSON.parse(text);
    return report;
  } catch (error) {
    throw new Error('Invalid quality area JSON report', { cause: error });
  }
}
