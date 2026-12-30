import { mkdirSync, realpathSync } from 'node:fs';
import { homedir } from 'node:os';
import path from 'node:path';
import { attempt } from '../../../shared/values/attempt/attempt.mts';
import { textOf } from '../../../shared/values/readers.mts';
import { realTemporaryDirectory } from '../temporary-files.mts';
import { PROJECT_FOLDER } from './aged-folders.mts';
import { privateCacheFolder, temporaryCacheFolder } from './writable-folder.mts';

export const SNAPSHOT_DIRECTORY_NAMES: readonly string[] = ['base', 'head'];
export const HEAD_CHECKOUTS_FOLDER = 'head-checkouts';
export const REUSABLE_HEAD_PREFIX = 'nitpicker-diff-head';

/** Where Linux keeps files in memory. */
export const MEMORY_FOLDER = '/dev/shm';

const TEMPORARY_PREFIX = 'nitpicker-diff-';
const OWNER_ONLY = 0o700;
const PROJECT_HASH = PROJECT_FOLDER;
const REUSABLE_SLOT = /^nitpicker-diff-head(?:-[1-9]\d*)?$/u;

type Environment = Readonly<Record<string, string | undefined>>;

function preferredCacheBase(environment: Environment): string {
  const configured = environment['XDG_CACHE_HOME'];
  const cache =
    configured !== undefined && configured.length > 0 && path.isAbsolute(configured)
      ? configured
      : path.join(homedir(), '.cache');
  return path.join(cache, 'nitpicker');
}

export function headCheckoutsRoot(environment: Environment = {}): string | undefined {
  const base = privateCacheFolder(preferredCacheBase(environment));
  if (base === undefined) {
    return undefined;
  }
  const folder = path.join(base, HEAD_CHECKOUTS_FOLDER);
  const created = attempt(() => {
    mkdirSync(folder, { recursive: true, mode: OWNER_ONLY });
    return realpathSync.native(folder);
  });
  return created.ok ? created.value : undefined;
}

function resolvedSpellings(folder: string): readonly string[] {
  const resolved = path.resolve(folder);
  const real = attempt(() => realpathSync.native(resolved));
  return real.ok && real.value !== resolved ? [resolved, real.value] : [resolved];
}

function candidateCheckoutsRoots(environment: Environment): readonly string[] {
  const raw = [
    path.join(preferredCacheBase(environment), HEAD_CHECKOUTS_FOLDER),
    path.join(temporaryCacheFolder(), HEAD_CHECKOUTS_FOLDER),
  ];
  return [...new Set(raw.flatMap(resolvedSpellings))];
}

function relativeInside(root: string, candidate: string): readonly string[] | undefined {
  const relative = path.relative(root, candidate);
  if (
    relative.length === 0 ||
    relative === '..' ||
    relative.startsWith(`..${path.sep}`) ||
    path.isAbsolute(relative)
  ) {
    return undefined;
  }
  return relative.split(path.sep);
}

function temporaryRoots(): readonly string[] {
  return [realTemporaryDirectory(), MEMORY_FOLDER];
}

function snapshotFolderBelow(temporaryRoot: string, candidate: string): string | undefined {
  const segments = relativeInside(temporaryRoot, candidate);
  if (
    segments === undefined ||
    segments.length < 2 ||
    !textOf(segments[0]).startsWith(TEMPORARY_PREFIX) ||
    !SNAPSHOT_DIRECTORY_NAMES.includes(textOf(segments[1]))
  ) {
    return undefined;
  }
  return path.join(temporaryRoot, textOf(segments[0]), textOf(segments[1]));
}

function reusableSnapshotFolder(candidate: string, environment: Environment): string | undefined {
  for (const root of candidateCheckoutsRoots(environment)) {
    const segments = relativeInside(root, candidate);
    if (
      segments !== undefined &&
      segments.length >= 3 &&
      PROJECT_HASH.test(textOf(segments[0])) &&
      REUSABLE_SLOT.test(textOf(segments[1])) &&
      segments[2] === 'head'
    ) {
      return path.join(root, textOf(segments[0]), textOf(segments[1]), 'head');
    }
  }
  return undefined;
}

export function snapshotWorktreeFolder(
  candidate: string,
  environment: Environment = {},
): string | undefined {
  for (const spelling of resolvedSpellings(candidate)) {
    const found =
      temporaryRoots()
        .map((root) => snapshotFolderBelow(root, spelling))
        .find((folder) => folder !== undefined) ?? reusableSnapshotFolder(spelling, environment);
    if (found !== undefined) {
      return found;
    }
  }
  return undefined;
}

function hasReusableCheckoutSegments(candidate: string): boolean {
  const segments = candidate.split(path.sep);
  return segments.some(
    (segment, index) =>
      segment === HEAD_CHECKOUTS_FOLDER &&
      PROJECT_HASH.test(textOf(segments[index + 1])) &&
      REUSABLE_SLOT.test(textOf(segments[index + 2])),
  );
}

export function isSnapshotWorktreeEntry(candidate: string): boolean {
  return resolvedSpellings(candidate).some(
    (spelling) =>
      hasReusableCheckoutSegments(spelling) ||
      temporaryRoots().some(
        (root) =>
          relativeInside(root, spelling)?.some((segment) =>
            segment.startsWith(TEMPORARY_PREFIX),
          ) === true,
      ),
  );
}
