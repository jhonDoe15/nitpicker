import { realpathSync, statSync } from 'node:fs';
import path from 'node:path';
import {
  PACKAGE_ROOT,
  SNAPSHOT_DIRECTORY_NAMES,
} from '../../../../core/tooling/tool-resolution.mts';
import { realTemporaryDirectory } from '../../../../core/tooling/temporary-files.mts';
import { textOf } from '../../../../shared/values/readers.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import { DRIVE_ROOT } from '../../../../shared/patterns/file-patterns.mts';

export const PROJECT_ROOT_OPTION = '--project-root';
export const POLICY_ROOT_OPTION = '--policy-root';
const LIVE_PROJECT_ROOT_OPTION = '--live-project-root';
const CONFIG_OPTION = '--config';
const IGNORE_PATH_OPTION = '--ignore-path';

const TRUSTED_TOOL_ROOT = PACKAGE_ROOT;
export type TypecheckOptions = StaticCheckOptions & { readonly environment: Environment };
const SUPPORTED_KINDS: ReadonlySet<string> = new Set(['prettier', 'typecheck', 'architecture']);

export type StaticCheckOptions = {
  readonly analyzerName: string;
  readonly kind: string;
  readonly projectRoot: string;
  readonly policyRoot: string;
  readonly toolRoot: string;
  readonly liveProjectRoot: string;
  readonly configRelativePath: string;
  readonly ignoreRelativePath: string | undefined;
  readonly includeOnly: string | undefined;
  readonly exclude: string | undefined;
  readonly patterns: readonly string[];
};

const VALUE_ARGUMENTS = new Set([
  '--analyzer-name',
  '--kind',
  PROJECT_ROOT_OPTION,
  POLICY_ROOT_OPTION,
  '--tool-root',
  LIVE_PROJECT_ROOT_OPTION,
  CONFIG_OPTION,
  IGNORE_PATH_OPTION,
  '--include-only',
  '--exclude',
]);

function recordValue(values: Map<string, string>, name: string, value: string): void {
  if (!VALUE_ARGUMENTS.has(name)) {
    throw new Error(`Unknown static-check adapter argument: ${name}`);
  }
  values.set(name, value);
}

function collectArguments(argumentList: readonly string[]): {
  values: Map<string, string>;
  patterns: string[];
} {
  const values = new Map<string, string>();
  const patterns: string[] = [];
  const remaining = argumentList.values();
  for (const name of remaining) {
    const { value } = remaining.next();
    if (value === undefined) {
      throw new Error(`${name} requires a value`);
    }
    if (name === '--pattern') {
      patterns.push(value);
    } else {
      recordValue(values, name, value);
    }
  }
  return { values, patterns };
}

export function parseArguments(argumentList: readonly string[]): StaticCheckOptions {
  const { values, patterns } = collectArguments(argumentList);
  const kind = requiredValue(values, '--kind');
  if (!SUPPORTED_KINDS.has(kind)) {
    throw new Error(`Unsupported static check: ${kind}`);
  }
  const toolRoot = realpathSync(requiredValue(values, '--tool-root'));
  if (toolRoot !== TRUSTED_TOOL_ROOT) {
    throw new Error('--tool-root must be the project checkout containing this adapter');
  }
  const liveProjectRoot = values.get(LIVE_PROJECT_ROOT_OPTION);
  const ignoreRelativePath = values.get(IGNORE_PATH_OPTION);
  return {
    analyzerName: requiredValue(values, '--analyzer-name'),
    kind,
    projectRoot: validatedSnapshotRoot(
      requiredValue(values, PROJECT_ROOT_OPTION),
      PROJECT_ROOT_OPTION,
    ),
    policyRoot: validatedSnapshotRoot(
      requiredValue(values, POLICY_ROOT_OPTION),
      POLICY_ROOT_OPTION,
    ),
    toolRoot,
    liveProjectRoot:
      liveProjectRoot === undefined
        ? PACKAGE_ROOT
        : directoryRoot(liveProjectRoot, LIVE_PROJECT_ROOT_OPTION),
    configRelativePath: normalizedRelativePath(requiredValue(values, CONFIG_OPTION), CONFIG_OPTION),
    ignoreRelativePath:
      ignoreRelativePath === undefined
        ? undefined
        : normalizedRelativePath(ignoreRelativePath, IGNORE_PATH_OPTION),
    includeOnly: values.get('--include-only'),
    exclude: values.get('--exclude'),
    patterns: patterns.map((value) => normalizedPattern(value)),
  };
}

function directoryRoot(value: string, name: string): string {
  const root = realpathSync(path.resolve(value));
  if (!statSync(root).isDirectory()) {
    throw new Error(`${name} must be a directory`);
  }
  return root;
}

export function validatedSnapshotRoot(value: string, name: string): string {
  const root = directoryRoot(value, name);
  return root === TRUSTED_TOOL_ROOT ? root : worktreeRoot(root, name);
}

export function validatedWorktreeRoot(value: string, name: string): string {
  return worktreeRoot(directoryRoot(value, name), name);
}

function worktreeRoot(root: string, name: string): string {
  const relativeToTemporaryRoot = path.relative(realTemporaryDirectory(), root);
  const segments = relativeToTemporaryRoot.split(path.sep);
  if (
    relativeToTemporaryRoot.startsWith(`..${path.sep}`) ||
    path.isAbsolute(relativeToTemporaryRoot) ||
    segments.length < 2 ||
    !textOf(segments[0]).startsWith('nitpicker-diff-') ||
    !SNAPSHOT_DIRECTORY_NAMES.includes(textOf(segments[1]))
  ) {
    throw new Error(`${name} must be inside a generated quality-diff worktree`);
  }
  return root;
}

function normalizedPattern(value: string): string {
  if (
    value.length === 0 ||
    path.posix.isAbsolute(value) ||
    DRIVE_ROOT.test(value) ||
    value.split('/').includes('..')
  ) {
    throw new Error('--pattern must stay within the analyzed snapshot');
  }
  return value.replaceAll('\\', '/');
}

export function normalizedRelativePath(
  value: string,
  context: string,
  place = 'the analyzed snapshot',
): string {
  const normalizedPath = path.posix.normalize(value.replaceAll('\\', '/')).replace(/^\.\//, '');
  if (
    normalizedPath.length === 0 ||
    normalizedPath === '..' ||
    normalizedPath.startsWith('../') ||
    path.posix.isAbsolute(normalizedPath) ||
    DRIVE_ROOT.test(normalizedPath)
  ) {
    throw new Error(`${context} must stay within ${place}`);
  }
  return normalizedPath;
}

function requiredValue(values: ReadonlyMap<string, string>, name: string): string {
  return requiredString(values.get(name), name);
}

export function requiredString(value: unknown, context: string): string {
  if (typeof value !== 'string' || value.length === 0) {
    throw new TypeError(`${context} must be a non-empty string`);
  }
  return value;
}
