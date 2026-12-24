import { createHash } from 'node:crypto';
import { mkdirSync } from 'node:fs';
import { homedir } from 'node:os';
import path from 'node:path';
import { privateCacheFolder } from '../../../../core/tooling/cache-folder/writable-folder.mts';
import { containedPath } from '../../../../shared/paths/contained-path.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import type { CargoWorkspace, RustContext } from '../rust-types.mts';

const HASH_LENGTH = 16;

type BuildFolder = {
  readonly projectRoot: string;
  readonly liveRoot: string;
  readonly snapshot: string;
};

function cacheRoot(environment: Environment): string {
  const cache = environment['XDG_CACHE_HOME'] ?? path.join(homedir(), '.cache');
  const preferred = path.join(cache, 'nitpicker');
  return path.join(privateCacheFolder(preferred) ?? preferred, 'cargo-target');
}

function buildRoot(environment: Environment, projectRoot: string): string {
  const configured = environment['CARGO_TARGET_DIR'];
  return configured === undefined || configured === ''
    ? cacheRoot(environment)
    : path.join(path.resolve(projectRoot, configured), 'nitpicker');
}

export function targetDirectoryOf(
  environment: Environment,
  { projectRoot, liveRoot, snapshot }: BuildFolder,
): string {
  const key = createHash('sha256').update(path.resolve(liveRoot)).digest('hex');
  const root = path.join(buildRoot(environment, projectRoot), key.slice(0, HASH_LENGTH));
  const directory = containedPath(root, snapshot, {
    outside: (name) => `snapshot name ${name} leaves ${root}`,
  });
  mkdirSync(directory, { recursive: true, mode: 0o700 });
  return directory;
}

export function inWorkspaceBuild(context: RustContext, workspace: CargoWorkspace): RustContext {
  const { projectRoot, liveRoot, snapshot, environment } = context;
  const offset = path.relative(projectRoot, workspace.workspaceRoot);
  if (liveRoot === undefined || offset === '') {
    return context;
  }
  const targetDirectory = targetDirectoryOf(environment, {
    projectRoot: workspace.workspaceRoot,
    liveRoot: path.resolve(liveRoot, offset),
    snapshot,
  });
  return { ...context, targetDirectory };
}
