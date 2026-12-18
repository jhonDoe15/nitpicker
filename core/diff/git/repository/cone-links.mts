import { lstatSync, readdirSync, readlinkSync } from 'node:fs';
import path from 'node:path';
import { runGit } from './command.mts';

/** The folders above `folder`, outermost first. */
export function parentsOf(folder: string): string[] {
  const parts = folder.split('/');
  return parts.slice(0, -1).map((_part, index) => parts.slice(0, index + 1).join('/'));
}

type LinkWalk = { readonly links: string[]; readonly pending: string[] };

function walkFolder(current: string, recursive: boolean, { links, pending }: LinkWalk): void {
  for (const entry of readdirSync(current, { withFileTypes: true })) {
    const entryPath = path.join(current, entry.name);
    if (entry.isSymbolicLink()) {
      links.push(entryPath);
    } else if (recursive && entry.isDirectory()) {
      pending.push(entryPath);
    }
  }
}

function linksIn(folder: string, recursive: boolean): string[] {
  const walk: LinkWalk = { links: [], pending: [folder] };
  for (const current of walk.pending) {
    walkFolder(current, recursive, walk);
  }
  return walk.links;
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

function isInCone(cone: readonly string[], folder: string): boolean {
  return cone.some((coneFolder) => folder === coneFolder || folder.startsWith(`${coneFolder}/`));
}

function partlyFilledParents(cone: readonly string[]): Set<string> {
  return new Set(cone.flatMap(parentsOf).filter((folder) => !isInCone(cone, folder)));
}

function brokenBySparseness(
  worktreeRoot: string,
  { commitSha, partlyFilled }: { readonly commitSha: string; readonly partlyFilled: Set<string> },
  link: string,
): boolean {
  const resolved = path.resolve(path.dirname(link), readlinkSync(link));
  if (!resolved.startsWith(`${worktreeRoot}${path.sep}`)) {
    return resolved === worktreeRoot;
  }
  const posixPath = path.relative(worktreeRoot, resolved).split(path.sep).join('/');
  const present = lstatSync(resolved, { throwIfNoEntry: false }) !== undefined;
  return partlyFilled.has(posixPath) || (!present && isAtHead(worktreeRoot, commitSha, posixPath));
}

/**
 * True when a link in the checked-out cone points at the root, at a folder above the cone (both
 * only partly filled here), or at a path the commit holds that the cone left out. This checks the
 * real checkout, reading the cone folders and the files beside their parents without entering
 * linked folders, so it catches every link the cone prediction missed. A link out of the
 * checkout, or to a path present in it (a loop included), resolves the same in a full checkout;
 * a present link is checked on its own, so a chain that ends outside the cone still counts.
 */
export function coneBreaksLinks(
  worktreeRoot: string,
  { commitSha, cone }: { readonly commitSha: string; readonly cone: readonly string[] },
): boolean {
  const partlyFilled = partlyFilledParents(cone);
  return linksBelowConeAndBesideParents(worktreeRoot, cone).some((link) =>
    brokenBySparseness(worktreeRoot, { commitSha, partlyFilled }, link),
  );
}
