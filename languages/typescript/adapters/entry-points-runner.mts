import { realpathSync } from 'node:fs';
import path from 'node:path';
import {
  type AdapterOutput,
  NOTHING_FOUND,
  writeAdapterText,
} from './typed/output/adapter-output.mts';
import { isInvokedModule } from './typed/output/invoked-module.mts';
import { PACKAGE_ROOT } from '../../../core/tooling/tool-resolution.mts';
import { loadGraphReport } from './dependency-graph/project-dependency-graph.mts';
import { snapshotWorktreeFolder } from '../../../core/tooling/cache-folder/snapshot-worktree.mts';
import { ANALYZER_NAME } from './entry-points.mts';
import { existingRoots } from '../preset/layout.mts';
import { readLayout } from '../preset/head-policy.mts';

import { PROJECT_ROOT_OPTION, POLICY_ROOT_OPTION } from './static-checks/arguments.mts';

type EntryPointOptions = {
  readonly projectRoot: string;
  readonly policyRoot: string;
  readonly toolRoot: string;
  readonly sourceRoots: readonly string[];
};

const TRUSTED_TOOL_ROOT = PACKAGE_ROOT;
const ARGUMENT_NAMES = [PROJECT_ROOT_OPTION, POLICY_ROOT_OPTION, '--tool-root', '--source-root'];

export function hostedRun(
  args: readonly string[],
  output: AdapterOutput,
  environment: Readonly<Record<string, string | undefined>> = {},
): Promise<number> {
  return writeAdapterText(
    'Entry-point differential adapter failed',
    () => entryPointReport(parseArguments(args, environment)),
    output,
  );
}

async function entryPointReport(options: EntryPointOptions): Promise<string> {
  const { projectRoot, policyRoot, sourceRoots } = options;
  if (existingRoots(projectRoot, sourceRoots).length === 0) {
    return NOTHING_FOUND;
  }
  return loadGraphReport(
    {
      projectRoot,
      policyRoot,
      patterns: existingRoots(projectRoot, readLayout().graphRoots),
      exclude: undefined,
    },
    ANALYZER_NAME,
  );
}

function collectArguments(argumentList: readonly string[]) {
  const values = new Map<string, string>();
  const sourceRoots: string[] = [];
  const remaining = argumentList.values();
  for (const name of remaining) {
    const { value } = remaining.next();
    if (!ARGUMENT_NAMES.includes(name) || value === undefined) {
      throw new Error(`Invalid entry-point adapter argument: ${name}`);
    }
    if (name === '--source-root') {
      sourceRoots.push(relativePath(value, name));
    } else {
      values.set(name, value);
    }
  }
  return { values, sourceRoots };
}

function parseArguments(
  argumentList: readonly string[],
  environment: Readonly<Record<string, string | undefined>>,
): EntryPointOptions {
  const { values, sourceRoots } = collectArguments(argumentList);
  if (sourceRoots.length === 0) {
    throw new Error('--source-root is required');
  }

  const toolRoot = realpathSync(requiredValue(values, '--tool-root'));
  if (toolRoot !== TRUSTED_TOOL_ROOT) {
    throw new Error(`--tool-root must resolve to ${TRUSTED_TOOL_ROOT}`);
  }

  return {
    projectRoot: validatedRoot(
      requiredValue(values, PROJECT_ROOT_OPTION),
      PROJECT_ROOT_OPTION,
      environment,
    ),
    policyRoot: validatedRoot(
      requiredValue(values, POLICY_ROOT_OPTION),
      POLICY_ROOT_OPTION,
      environment,
    ),
    toolRoot,
    sourceRoots,
  };
}

function validatedRoot(
  value: string,
  name: string,
  environment: Readonly<Record<string, string | undefined>>,
): string {
  const root = realpathSync(value);
  if (root === PACKAGE_ROOT || snapshotWorktreeFolder(root, environment) !== undefined) {
    return root;
  }
  throw new Error(
    `${name} must be inside a generated quality-diff worktree or the trusted package`,
  );
}

function requiredValue(values: ReadonlyMap<string, string>, name: string): string {
  const value = values.get(name);
  if (value === undefined) {
    throw new Error(`${name} is required`);
  }
  return value;
}

function relativePath(value: string, name: string): string {
  const normalized = value.replaceAll('\\', '/');
  if (
    normalized.length === 0 ||
    path.isAbsolute(normalized) ||
    normalized === '..' ||
    normalized.startsWith('../')
  ) {
    throw new Error(`${name} must stay within the analyzed snapshot`);
  }
  return normalized.replace(/^\.\//, '').replace(/\/$/, '');
}

if (isInvokedModule(import.meta.url)) {
  process.exitCode = await hostedRun(process.argv.slice(2), process, process.env);
}
