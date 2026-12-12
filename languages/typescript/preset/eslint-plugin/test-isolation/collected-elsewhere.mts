import { existsSync, readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { ancestorDirectories as untypedAncestorDirectories } from '../../../../../shared/filesystem.mts';
import { posixRelative as untypedPosixRelative } from '../../../../../shared/project-files/tree-walk.mts';
import { fieldOf, parseJson } from '../../../../../shared/values/readers.mts';
import {
  defaultTestFiles,
  testFileMatcher,
} from '../../test-runner/test-files/test-file-patterns.mts';

type FileMatcher = (file: string) => boolean;
type Folder = {
  readonly directory: string;
  readonly runner: string | undefined;
  readonly repository: boolean;
};

const ancestorDirectories: (directory: string) => string[] = untypedAncestorDirectories;
const posixRelative: (from: string, to: string) => string = untypedPosixRelative;

const MARKERS = new Set(['package.json', 'pnpm-workspace.yaml', 'lerna.json', 'nx.json']);
const CONFIG_RUNNERS: readonly (readonly [RegExp, string])[] = [
  [/^jest\.config\.[cm]?[jt]s(?:on)?$/u, 'jest'],
  [/^vitest\.(?:config|workspace)\.[cm]?[jt]s$/u, 'vitest'],
  [/^playwright(?:-ct)?\.config\.[cm]?[jt]s$/u, 'playwright'],
];
const SCRIPT_RUNNERS: readonly (readonly [RegExp, string])[] = [
  [/\bvitest\b/u, 'vitest'],
  [/\b(?:jest|backstage-cli|react-scripts|craco)\b/u, 'jest'],
  [/\bplaywright\b/u, 'playwright'],
  [/\bmocha\b/u, 'mocha'],
  [/\bnode\b[^&|;]*\s--test\b/u, 'node'],
];
const PLAYWRIGHT_TEST_NAME = /(?:^|\/)[^/]+\.(?:e2e|spec|test)\.[cm]?[jt]sx?$/u;
const folders = new Map<string, Folder | undefined>();

function readManifest(manifest: string): unknown {
  try {
    return parseJson(readFileSync(manifest, 'utf8'));
  } catch (error) {
    return { kind: 'unreadable-manifest', reason: String(error) };
  }
}

function scriptRunner(directory: string): string | undefined {
  const manifest = path.join(directory, 'package.json');
  if (!existsSync(manifest)) {
    return undefined;
  }
  const script = fieldOf(fieldOf(readManifest(manifest), 'scripts'), 'test');
  const text = typeof script === 'string' ? script : '';
  return SCRIPT_RUNNERS.find(([pattern]) => pattern.test(text))?.[1];
}

function listed(directory: string): string[] {
  try {
    return readdirSync(directory);
  } catch {
    return [];
  }
}

function folderOf(directory: string): Folder | undefined {
  if (folders.has(directory)) {
    return folders.get(directory);
  }
  const names = listed(directory);
  const configured = CONFIG_RUNNERS.find(([pattern]) => names.some((name) => pattern.test(name)));
  const marked = configured !== undefined || names.some((name) => MARKERS.has(name));
  const repository = names.includes('.git');
  const folder =
    marked || repository
      ? { directory, runner: configured?.[1] ?? scriptRunner(directory), repository }
      : undefined;
  folders.set(directory, folder);
  return folder;
}

function defaultMatcher(runner: string): FileMatcher {
  return runner === 'playwright'
    ? (file) => PLAYWRIGHT_TEST_NAME.test(file)
    : testFileMatcher(defaultTestFiles(runner));
}

export function projectFolders(filename: string): readonly Folder[] {
  const found: Folder[] = [];
  for (const directory of ancestorDirectories(path.dirname(filename))) {
    const folder = folderOf(directory);
    if (folder !== undefined) {
      found.push(folder);
    }
    if (folder?.repository === true) {
      return found;
    }
  }
  return found.slice(0, 1);
}

function isInside(directory: string, cwd: string): boolean {
  const relative = path.relative(path.resolve(cwd), path.resolve(directory));
  return relative !== '' && !relative.startsWith('..') && !path.isAbsolute(relative);
}

export function folderRelativePaths(filename: string): string[] {
  return projectFolders(filename).map(({ directory }) => posixRelative(directory, filename));
}

export function isCollectedByNestedRunner(filename: string, cwd: string): boolean {
  return projectFolders(filename).some(
    ({ directory, runner }) =>
      runner !== undefined &&
      isInside(directory, cwd) &&
      defaultMatcher(runner)(posixRelative(directory, filename)),
  );
}
