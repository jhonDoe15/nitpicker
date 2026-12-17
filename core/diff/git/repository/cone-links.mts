import { type Dirent, existsSync, readdirSync, readlinkSync } from 'node:fs';
import path from 'node:path';
import { runGit } from './command.mts';

/** The folders above `folder`, outermost first. */
export function parentsOf(folder: string): string[] {
  const parts = folder.split('/');
  return parts.slice(0, -1).map((_part, index) => parts.slice(0, index + 1).join('/'));
}

function linksIn(folder: string, recursive: boolean): string[] {
  const entries: Dirent[] = readdirSync(folder, { withFileTypes: true, recursive });
  return entries
    .filter((entry) => entry.isSymbolicLink())
    .map((entry) => path.join(entry.parentPath, entry.name));
}

function linksBelowConeAndBesideParents(worktreeRoot: string, cone: readonly string[]): string[] {
  const parents = new Set(['', ...cone.flatMap(parentsOf)]);
  const besideParents = [...parents].flatMap((folder) =>
    linksIn(path.join(worktreeRoot, folder), false),
  );
  const inCone = cone.flatMap((folder) => linksIn(path.join(worktreeRoot, folder), true));
  return [...new Set([...besideParents, ...inCone])];
}

function isAtHead(worktreeRoot: string, commitSha: string, file: string): boolean {
  const listed = runGit(worktreeRoot, ['--literal-pathspecs', 'ls-tree', commitSha, '--', file]);
  return listed.length > 0;
}

function brokenBySparseness(worktreeRoot: string, commitSha: string, link: string): boolean {
  const resolved = path.resolve(path.dirname(link), readlinkSync(link));
  if (!resolved.startsWith(`${worktreeRoot}${path.sep}`)) {
    return true;
  }
  const posixPath = path.relative(worktreeRoot, resolved).split(path.sep).join('/');
  return !existsSync(resolved) && isAtHead(worktreeRoot, commitSha, posixPath);
}

/**
 * True when a link in the checked-out cone points out of the checkout, or at a path the commit
 * holds but the cone left out. This checks the real checkout, so it catches every link the cone
 * prediction missed; it reads only the cone folders and the files beside their parents.
 */
export function coneBreaksLinks(
  worktreeRoot: string,
  { commitSha, cone }: { readonly commitSha: string; readonly cone: readonly string[] },
): boolean {
  return linksBelowConeAndBesideParents(worktreeRoot, cone).some((link) =>
    brokenBySparseness(worktreeRoot, commitSha, link),
  );
}
