import { existsSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { realTemporaryDirectory } from '../../../../../core/tooling/temporary-files.mts';
import { SNAPSHOT_DIRECTORY_NAMES } from '../../../../../core/tooling/tool-resolution.mts';
import { repositoryDirectories } from '../../../../../shared/filesystem.mts';
import { escapeRegExp } from '../../../../../shared/paths/glob.mts';

const WORKTREE_PREFIX = 'nitpicker-diff-';

function snapshotFolderOf(projectRoot: string): string | undefined {
  const [worktree = '', snapshot = ''] = path
    .relative(realTemporaryDirectory(), projectRoot)
    .split(path.sep);
  return worktree.startsWith(WORKTREE_PREFIX) && SNAPSHOT_DIRECTORY_NAMES.includes(snapshot)
    ? path.join(realTemporaryDirectory(), worktree, snapshot)
    : undefined;
}

type Place = { readonly folder: string; readonly projectRoot: string };

function snapshotPlaces(projectRoot: string): Place[] {
  const folder = snapshotFolderOf(projectRoot);
  return folder === undefined ? [] : [{ folder, projectRoot }];
}

function checkoutPlaces(liveProjectRoot: string): Place[] {
  const real = existsSync(liveProjectRoot) ? realpathSync(liveProjectRoot) : liveProjectRoot;
  return [...new Set([liveProjectRoot, real])].flatMap((projectRoot) => {
    const folder = repositoryDirectories(projectRoot).at(-1);
    return folder === undefined || folder === path.dirname(folder) ? [] : [{ folder, projectRoot }];
  });
}

function relativeFrom(projectRoot: string, match: string): string {
  const relative = path.relative(projectRoot, path.resolve(match)).split(path.sep).join('/');
  return relative.length === 0 ? '.' : relative;
}

function withoutFolder(message: string, { folder, projectRoot }: Place): string {
  const spellings = [...new Set([folder, folder.split(path.sep).join('/')])].map(escapeRegExp);
  const pattern = new RegExp(
    `(?<![\\w.\\-/]|(?<!import\\()")(?:${spellings.join('|')})(?:/[^\\s'"()<>\\[\\]{},;:|&]*|(?![\\w-]|\\.\\w))`,
    'gu',
  );
  return message.replaceAll(pattern, (match) => relativeFrom(projectRoot, match));
}

export type MessageRoots = {
  readonly projectRoot: string;
  readonly liveProjectRoot: string;
};

export function withRelativePaths(
  message: string,
  { projectRoot, liveProjectRoot }: MessageRoots,
): string {
  return [...snapshotPlaces(projectRoot), ...checkoutPlaces(liveProjectRoot)].reduce(
    withoutFolder,
    message,
  );
}
