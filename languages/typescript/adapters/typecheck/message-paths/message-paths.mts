import { existsSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { snapshotWorktreeFolder } from '../../../../../core/tooling/cache-folder/snapshot-worktree.mts';
import { repositoryDirectories } from '../../../../../shared/filesystem.mts';
import { escapeRegExp } from '../../../../../shared/paths/glob.mts';

function snapshotFolderOf(
  projectRoot: string,
  environment: Readonly<Record<string, string | undefined>> | undefined,
): string | undefined {
  return snapshotWorktreeFolder(projectRoot, environment);
}

type Place = { readonly folder: string; readonly projectRoot: string };

function snapshotPlaces(
  projectRoot: string,
  environment: Readonly<Record<string, string | undefined>> | undefined,
): Place[] {
  const folder = snapshotFolderOf(projectRoot, environment);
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
  readonly environment?: Readonly<Record<string, string | undefined>> | undefined;
};

export function withRelativePaths(
  message: string,
  { projectRoot, liveProjectRoot, environment }: MessageRoots,
): string {
  return [...snapshotPlaces(projectRoot, environment), ...checkoutPlaces(liveProjectRoot)].reduce(
    withoutFolder,
    message,
  );
}
