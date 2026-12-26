import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import path from 'node:path';
import { isDeepStrictEqual } from 'node:util';
import { privateCacheFolder } from '../../../../core/tooling/cache-folder/writable-folder.mts';
import { containedPath } from '../../../../shared/paths/contained-path.mts';
import { repositoryDirectories } from '../../../../shared/filesystem.mts';
import { useProjectFolder } from './build-folders/unused-folders.mts';
import { valueOr } from '../../../../shared/values/attempt/attempt.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import type { CargoWorkspace, RustContext } from '../rust-types.mts';

const HASH_LENGTH = 16;
const CARGO_SETTINGS = ['.cargo/config.toml', '.cargo/config'];
const NAMES_OTHER_FILES = /\b(?:include|relative)\b/u;

type BuildFolder = {
  readonly liveRoot: string;
  readonly name: string;
};

function cacheRoot(environment: Environment): string {
  const cache = environment['XDG_CACHE_HOME'] ?? path.join(homedir(), '.cache');
  const preferred = path.join(cache, 'nitpicker');
  return path.join(privateCacheFolder(preferred) ?? preferred, 'cargo-target');
}

function buildRoot(environment: Environment, liveRoot: string): string {
  const configured = environment['CARGO_TARGET_DIR'];
  return configured === undefined || configured === ''
    ? cacheRoot(environment)
    : path.join(path.resolve(liveRoot, configured), 'nitpicker');
}

export function targetDirectoryOf(
  environment: Environment,
  { liveRoot, name }: BuildFolder,
): string {
  const key = createHash('sha256').update(path.resolve(liveRoot)).digest('hex');
  const root = path.join(buildRoot(environment, liveRoot), key.slice(0, HASH_LENGTH));
  const directory = containedPath(root, name, {
    outside: (folder) => `build folder ${folder} leaves ${root}`,
  });
  useProjectFolder(root, path.resolve(liveRoot));
  mkdirSync(directory, { recursive: true, mode: 0o700 });
  return directory;
}

function cargoSettings(projectRoot: string): readonly string[] {
  return repositoryDirectories(projectRoot).flatMap((folder) =>
    CARGO_SETTINGS.map((file) => valueOr(() => readFileSync(path.join(folder, file), 'utf8'), '')),
  );
}

function hasLiveSettings({ projectRoot, liveRoot }: RustContext): boolean {
  if (projectRoot === liveRoot) {
    return true;
  }
  const settings = cargoSettings(projectRoot);
  return (
    isDeepStrictEqual(settings, cargoSettings(liveRoot)) &&
    !settings.some((text) => NAMES_OTHER_FILES.test(text))
  );
}

export function inWorkspaceBuild(
  context: RustContext,
  workspace: CargoWorkspace,
  builds: 'checks' | 'tests',
): RustContext {
  const { projectRoot, liveRoot, environment, snapshot } = context;
  const offset = path.relative(projectRoot, workspace.workspaceRoot);
  const targetDirectory = targetDirectoryOf(environment, {
    liveRoot: path.resolve(liveRoot, offset),
    name: hasLiveSettings(context) ? builds : `${builds}-${snapshot}`,
  });
  return { ...context, targetDirectory };
}
