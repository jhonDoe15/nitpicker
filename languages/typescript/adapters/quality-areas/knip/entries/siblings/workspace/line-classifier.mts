import path from 'node:path';
import { addToGroup, appendAll } from '../../../../../../../../shared/lists/lists.mts';
import { CODE_FILE } from '../../../../../../../../shared/patterns/file-patterns.mts';
import { isInside } from './fixed-grep.mts';
import type { SiblingImports, WorkspaceMember, WorkspaceSearch } from './workspace-cache.mts';

export const SIBLING_TEST_FILE =
  /(?:^|\/)(?:__tests__|__mocks__|tests?|e2e)\/|\.(?:test|spec|stories|story)\.[^/]+$/u;

const QUOTES = ['"', "'", '`'] as const;
const WHITESPACE = /\s/u;
const MIN_QUOTED_PARTS = 3;

type ClassificationInput = {
  readonly workspaceRoot: string;
  readonly targets: readonly WorkspaceMember[];
  readonly allMembers: readonly WorkspaceMember[];
  readonly aliasesByTarget: ReadonlyMap<string, readonly string[]>;
};

type PrefixRule = {
  readonly prefix: string;
  readonly targets: readonly WorkspaceMember[];
};

type LookupTables = {
  readonly byName: ReadonlyMap<string, readonly WorkspaceMember[]>;
  readonly byFolder: ReadonlyMap<string, readonly WorkspaceMember[]>;
  readonly prefixesByChar: ReadonlyMap<string, readonly PrefixRule[]>;
  readonly emptyPrefixTargets: readonly WorkspaceMember[];
};

type TargetBuckets = {
  readonly subpaths: Set<string>;
  readonly files: Set<string>;
};

type LineState = {
  readonly workspaceRoot: string;
  readonly tables: LookupTables;
  readonly ownersOf: (absFile: string) => readonly string[];
  readonly buckets: ReadonlyMap<string, TargetBuckets>;
};

type MatchedFile = {
  readonly absFile: string;
  readonly owners: readonly string[];
  readonly state: LineState;
};

function prefixTablesOf(
  targets: readonly WorkspaceMember[],
  aliasesByTarget: ReadonlyMap<string, readonly string[]>,
): Pick<LookupTables, 'prefixesByChar' | 'emptyPrefixTargets'> {
  const targetsByPrefix = new Map<string, WorkspaceMember[]>();
  for (const target of targets) {
    for (const prefix of aliasesByTarget.get(target.dir) ?? []) {
      addToGroup(targetsByPrefix, prefix, target);
    }
  }
  const prefixesByChar = new Map<string, PrefixRule[]>();
  const emptyPrefixTargets: WorkspaceMember[] = [];
  for (const [prefix, matched] of targetsByPrefix) {
    const first = prefix[0];
    if (first === undefined) {
      appendAll(emptyPrefixTargets, matched);
    } else {
      addToGroup(prefixesByChar, first, { prefix, targets: matched });
    }
  }
  return { prefixesByChar, emptyPrefixTargets };
}

function lookupTablesOf(
  targets: readonly WorkspaceMember[],
  aliasesByTarget: ReadonlyMap<string, readonly string[]>,
): LookupTables {
  const byName = new Map<string, WorkspaceMember[]>();
  const byFolder = new Map<string, WorkspaceMember[]>();
  for (const target of targets) {
    addToGroup(byName, target.name, target);
    addToGroup(byFolder, path.basename(target.dir), target);
  }
  return { byName, byFolder, ...prefixTablesOf(targets, aliasesByTarget) };
}

function packageCandidatesOf(segment: string): readonly (readonly [string, string])[] {
  const first = segment.indexOf('/');
  if (first <= 0) {
    return [];
  }
  const second = segment.indexOf('/', first + 1);
  const splits = second > first + 1 ? [first, second] : [first];
  return splits.flatMap((slash) => {
    const subpath = segment.slice(slash + 1);
    return subpath === '' || WHITESPACE.test(subpath)
      ? []
      : [[segment.slice(0, slash), subpath] as const];
  });
}

function isSiblingOwner(owners: readonly string[], targetDir: string): boolean {
  return owners.some((owner) => !(isInside(targetDir, owner) || isInside(owner, targetDir)));
}

function addSiblingFiles(
  targets: readonly WorkspaceMember[],
  { absFile, owners, state }: MatchedFile,
): void {
  for (const target of targets) {
    if (isSiblingOwner(owners, target.dir)) {
      state.buckets.get(target.dir)?.files.add(absFile);
    }
  }
}

function addSiblingSubpaths(
  targets: readonly WorkspaceMember[],
  subpath: string,
  { owners, state }: MatchedFile,
): void {
  for (const target of targets) {
    if (isSiblingOwner(owners, target.dir)) {
      state.buckets.get(target.dir)?.subpaths.add(subpath);
    }
  }
}

function recordPackageSegment(segment: string, match: MatchedFile): void {
  for (const [name, subpath] of packageCandidatesOf(segment)) {
    addSiblingSubpaths(match.state.tables.byName.get(name) ?? [], subpath, match);
  }
}

function recordRelativeSegment(segment: string, match: MatchedFile): void {
  if (!(segment.startsWith('./') || segment.startsWith('../'))) {
    return;
  }
  for (const part of segment.split('/').slice(1)) {
    addSiblingFiles(match.state.tables.byFolder.get(part) ?? [], match);
  }
}

function recordAliasSegment(segment: string, match: MatchedFile): void {
  addSiblingFiles(match.state.tables.emptyPrefixTargets, match);
  const first = segment[0];
  if (first === undefined) {
    return;
  }
  for (const rule of match.state.tables.prefixesByChar.get(first) ?? []) {
    if (segment.startsWith(rule.prefix)) {
      addSiblingFiles(rule.targets, match);
    }
  }
}

function ownerLookup(
  allMembers: readonly WorkspaceMember[],
): (absFile: string) => readonly string[] {
  const dirs = [...new Set(allMembers.map(({ dir }) => dir))];
  const known = new Map<string, readonly string[]>();
  return (absFile) => {
    const cached = known.get(absFile);
    if (cached !== undefined) {
      return cached;
    }
    const owners = dirs.filter((dir) => isInside(absFile, dir));
    known.set(absFile, owners);
    return owners;
  };
}

function quotedSegmentsOf(text: string): string[] {
  return QUOTES.flatMap((quote) => {
    if (!text.includes(quote)) {
      return [];
    }
    const parts = text.split(quote);
    return parts.length < MIN_QUOTED_PARTS ? [] : parts.slice(1, -1);
  });
}

function parsedCodeLine(
  line: string,
): { readonly file: string; readonly segments: readonly string[] } | undefined {
  const split = line.indexOf('\0');
  if (split < 0) {
    return undefined;
  }
  const file = line.slice(0, split);
  if (!CODE_FILE.test(file) || SIBLING_TEST_FILE.test(file)) {
    return undefined;
  }
  const segments = quotedSegmentsOf(line.slice(split + 1));
  return segments.length === 0 ? undefined : { file, segments };
}

function classifyLine(line: string, state: LineState): void {
  const parsed = parsedCodeLine(line);
  if (parsed === undefined) {
    return;
  }
  const absFile = path.join(state.workspaceRoot, parsed.file);
  const owners = state.ownersOf(absFile);
  if (owners.length === 0) {
    return;
  }
  const match: MatchedFile = { absFile, owners, state };
  for (const segment of parsed.segments) {
    recordPackageSegment(segment, match);
    recordRelativeSegment(segment, match);
    recordAliasSegment(segment, match);
  }
}

export function classifyWorkspaceLines(
  input: ClassificationInput,
  lines: readonly string[],
): WorkspaceSearch {
  const buckets = new Map<string, TargetBuckets>(
    input.targets.map(({ dir }) => [dir, { subpaths: new Set(), files: new Set() }]),
  );
  const state: LineState = {
    workspaceRoot: input.workspaceRoot,
    tables: lookupTablesOf(input.targets, input.aliasesByTarget),
    ownersOf: ownerLookup(input.allMembers),
    buckets,
  };
  for (const line of lines) {
    classifyLine(line, state);
  }
  const entries = [...buckets].map(
    ([dir, { subpaths, files }]): readonly [string, SiblingImports] => [
      dir,
      { subpaths: [...subpaths], files: [...files] },
    ],
  );
  return Object.fromEntries(entries);
}
