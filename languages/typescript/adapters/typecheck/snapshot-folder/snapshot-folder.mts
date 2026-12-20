import path from 'node:path';
import { realTemporaryDirectory } from '../../../../../core/tooling/temporary-files.mts';
import { SNAPSHOT_DIRECTORY_NAMES } from '../../../../../core/tooling/tool-resolution.mts';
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

function relativeFrom(projectRoot: string, match: string): string {
  const relative = path.relative(projectRoot, path.resolve(match)).split(path.sep).join('/');
  return relative.length === 0 ? '.' : relative;
}

export function withoutSnapshotFolder(message: string, projectRoot: string): string {
  const folder = snapshotFolderOf(projectRoot);
  if (folder === undefined) {
    return message;
  }
  const spellings = [...new Set([folder, folder.split(path.sep).join('/')])].map(escapeRegExp);
  const pattern = new RegExp(
    `(?<![\\w.\\-/])(?:${spellings.join('|')})(?:/[^\\s'"()<>\\[\\]{},;:|&]*|(?![\\w-]|\\.\\w))`,
    'gu',
  );
  return message.replaceAll(pattern, (match) => relativeFrom(projectRoot, match));
}
