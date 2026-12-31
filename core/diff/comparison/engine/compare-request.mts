import { formatAgnosticText } from '../../../../shared/source-text/format-tokens.mts';
import { normalizeGitPath } from '../../git/normalize.mts';
import type { CompareRequest } from '../model/compare-types.mts';
import type { MatchedCode, TouchedEntry, TrackedFinding } from '../model/finding-types.mts';
import type { DeclaredMoves } from '../moved-names/declared/move-types.mts';

type Text = readonly [boolean, string, number, number, string];

function declaredFields(declared: DeclaredMoves): object {
  return {
    names: [...declared.names],
    bare: [...declared.bare],
    filePackages: [...declared.filePackages].map(([file, packages]) => [file, [...packages]]),
    covered: [...declared.covered],
    folders: [...declared.folders],
    packageDirs: [...declared.packageDirs],
  };
}

function headsWhere(
  head: readonly TrackedFinding[],
  applies: (finding: TrackedFinding) => boolean,
): number[] {
  return head.flatMap((finding, index) => (applies(finding) ? [index] : []));
}

function occurrenceKey({ tool, rule, identity }: TrackedFinding): string {
  return JSON.stringify([
    tool,
    rule,
    identity.replace(/#\d+$/u, '').replace(/([|:]occurrence:)\d+/u, '$1'),
  ]);
}

function lineTexts(
  { base, head, renames }: Sides,
  changed: ReadonlyMap<string, TouchedEntry>,
): Text[] {
  const sides = new Map<string, { base: string[]; head: string[] }>();
  for (const [path, { added, sources }] of changed) {
    if (!added && typeof sources?.base === 'string' && typeof sources.head === 'string') {
      sides.set(path, {
        base: sources.base.split(/\r?\n/u),
        head: sources.head.split(/\r?\n/u),
      });
    }
  }
  if (sides.size === 0) {
    return [];
  }
  const texts = new Map<string, Text>();
  const add = (isHead: boolean, path: string, { location }: TrackedFinding): void => {
    const lines = sides.get(path)?.[isHead ? 'head' : 'base'];
    const line = location?.line;
    if (lines === undefined || line === undefined) {
      return;
    }
    const column = location?.column;
    const columns = column !== undefined && Number.isInteger(column) && column > 0 ? column - 1 : 0;
    for (const from of new Set([0, columns])) {
      const text = lines[line - 1]?.slice(from);
      const key = JSON.stringify([isHead, path, line, from]);
      if (text !== undefined && !texts.has(key)) {
        texts.set(key, [isHead, path, line, from, formatAgnosticText(text, path)]);
      }
    }
  };
  for (const finding of head) {
    add(true, finding.path, finding);
  }
  const headPaths = new Map<string, Set<string>>();
  for (const finding of head) {
    const key = occurrenceKey(finding);
    headPaths.set(key, (headPaths.get(key) ?? new Set()).add(finding.path));
  }
  for (const finding of base) {
    const path = normalizeGitPath(finding.path);
    const read = new Set(headPaths.get(occurrenceKey(finding)));
    for (const headPath of read.add(renames.get(path) ?? path)) {
      add(false, headPath, finding);
    }
  }
  return [...texts.values()];
}

type Sides = {
  readonly base: readonly TrackedFinding[];
  readonly head: readonly TrackedFinding[];
  readonly renames: ReadonlyMap<string, string>;
};

function touchedFields(touchedCode: MatchedCode, sides: Sides): object {
  const { head } = sides;
  const strict = (finding: TrackedFinding): boolean =>
    finding.classification === 'enforceable' && touchedCode.isStrictRule(finding.rule, finding);
  return {
    files: [...touchedCode.changedLines].map(
      ([path, { added, ranges, inserted, deletions, hunks, carried }]) => [
        path,
        { added, ranges, inserted, deletions, hunks, carried },
      ],
    ),
    strict: headsWhere(head, strict),
    meet: headsWhere(
      head,
      (finding) => touchedCode.mustMeetOnEditedLines?.(finding.rule, finding) === true,
    ),
    texts: lineTexts(sides, touchedCode.changedLines),
  };
}

export function compareRequest({
  baseFindings,
  headFindings,
  baseToHeadRenames = new Map<string, string>(),
  baseToHeadDirectories,
  baseToHeadPackages,
  baseToHeadDeclared,
  touchedCode,
  unknownOnBase,
}: CompareRequest): string {
  const sides = { base: baseFindings, head: headFindings, renames: baseToHeadRenames };
  return JSON.stringify({
    base: baseFindings,
    head: headFindings,
    renames: [...baseToHeadRenames],
    directories: [...(baseToHeadDirectories ?? [])],
    packages: [...(baseToHeadPackages ?? [])],
    declared: baseToHeadDeclared === undefined ? undefined : declaredFields(baseToHeadDeclared),
    touched: touchedCode === undefined ? undefined : touchedFields(touchedCode, sides),
    unknown: headsWhere(headFindings, (finding) => unknownOnBase?.(finding) === true),
  });
}
