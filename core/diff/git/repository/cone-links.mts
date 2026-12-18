import { lstatSync, readdirSync, readlinkSync } from 'node:fs';
import path from 'node:path';
import { runGit } from './command.mts';

/** The folders above `folder`, outermost first. */
export function parentsOf(folder: string): string[] {
  const parts = folder.split('/');
  return parts.slice(0, -1).map((_part, index) => parts.slice(0, index + 1).join('/'));
}

/**
 * The links in `folder`, and below it when `recursive`. The walk never enters a linked folder:
 * Node's own recursive walk does, which loops on a link to a folder above it and walks whatever
 * a link out of the repository names.
 */
function linksIn(folder: string, recursive: boolean): string[] {
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const entryPath = path.join(folder, entry.name);
    if (entry.isSymbolicLink()) {
      return [entryPath];
    }
    return recursive && entry.isDirectory() ? linksIn(entryPath, true) : [];
  });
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

const OUT_OF_CHECKOUT = /^\.\.(?:\/|$)/u;

/** The root and the folders above the cone that the checkout fills only in part. */
function partlyFilledFolders(cone: readonly string[]): Set<string> {
  const inCone = (folder: string) =>
    cone.some((coneFolder) => folder === coneFolder || folder.startsWith(`${coneFolder}/`));
  return new Set(['', ...cone.flatMap(parentsOf).filter((folder) => !inCone(folder))]);
}

/**
 * A link is broken by the cone when it names a folder the checkout fills only in part, or a path
 * the commit holds that is missing here. A target out of the checkout, or one present here (a
 * link loop included), resolves the same in a full checkout; a present link is checked itself.
 */
function brokenBySparseness(
  worktreeRoot: string,
  { commitSha, partlyFilled }: { readonly commitSha: string; readonly partlyFilled: Set<string> },
  link: string,
): boolean {
  const resolved = path.resolve(path.dirname(link), readlinkSync(link));
  const posixPath = path.relative(worktreeRoot, resolved).split(path.sep).join('/');
  if (partlyFilled.has(posixPath)) {
    return true;
  }
  const present = lstatSync(resolved, { throwIfNoEntry: false }) !== undefined;
  if (OUT_OF_CHECKOUT.test(posixPath) || present) {
    return false;
  }
  return isAtHead(worktreeRoot, commitSha, posixPath);
}

/**
 * True when a link in the checked-out cone points at a path the commit holds but the cone left
 * out or filled only in part. This checks the real checkout, so it catches every link the cone
 * prediction missed; it reads only the cone folders and the files beside their parents. A failure
 * while reading counts as broken, so the caller falls back to a full checkout.
 */
export function coneBreaksLinks(
  worktreeRoot: string,
  { commitSha, cone }: { readonly commitSha: string; readonly cone: readonly string[] },
): boolean {
  const partlyFilled = partlyFilledFolders(cone);
  try {
    return linksBelowConeAndBesideParents(worktreeRoot, cone).some((link) =>
      brokenBySparseness(worktreeRoot, { commitSha, partlyFilled }, link),
    );
  } catch {
    return true;
  }
}
