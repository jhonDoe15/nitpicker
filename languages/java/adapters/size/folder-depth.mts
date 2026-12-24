import { FOLDER_DEPTH_DEFAULTS } from '../../../../shared/project-rules/size-rules.mts';
import { isGeneratedOutput } from '../../../../shared/rules/output/generated.mts';
import { folderDepthFindings } from '../../../../shared/rules/size/folder-depth.mts';
import { callUntyped, findingsOf, type JavaFinding } from '../typed/java-values.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';

type PackageEntry = { readonly path: string; readonly packagePath: string };

type FolderDepthOptions = {
  readonly analyzerName: string;
  readonly thresholds?: unknown;
  readonly exceptions?: unknown;
  readonly rootEntries?: readonly PackageEntry[];
};

const WORDING = {
  subject: 'Package',
  below: 'the root package',
  advice: (limit: number) =>
    `Keep packages at most ${String(limit)} levels below the root package: group by responsibility instead of nesting.`,
};

function segments(packagePath: string): string[] {
  return packagePath === '' ? [] : packagePath.split('/');
}

const DESCRIPTORS = new Set(['module-info.java', 'package-info.java']);

function votesForRoot({ path: file, packagePath }: PackageEntry): boolean {
  return packagePath !== '' && !DESCRIPTORS.has(file.slice(file.lastIndexOf('/') + 1));
}

const SOURCE_TREE = /(?:^|\/)src\/[^/]+\/(?:java|kotlin)\//u;

function moduleOf({ path: file }: PackageEntry): string {
  return file.slice(0, Math.max(0, file.search(SOURCE_TREE)));
}

const DOMINANT_SHARE = 0.75;

function dominantPrefix(entries: readonly PackageEntry[]): string[] {
  const voting = entries.filter(votesForRoot).map(({ packagePath }) => segments(packagePath));
  const counts = new Map<string, number>();
  for (const [top = ''] of voting) {
    counts.set(top, (counts.get(top) ?? 0) + 1);
  }
  const [dominant] = [...counts].find(([, votes]) => votes >= voting.length * DOMINANT_SHARE) ?? [];
  const kept = voting.filter(([top]) => dominant === undefined || top === dominant);
  const [first = [], ...others] = kept;
  const length = others.reduce(
    (shortest, other) => Math.min(shortest, sharedLength(first, other)),
    first.length,
  );
  return first.slice(0, length);
}

function sharedLength(prefix: readonly string[], other: readonly string[]): number {
  const mismatch = prefix.findIndex((part, index) => other[index] !== part);
  return mismatch === -1 ? prefix.length : mismatch;
}

function depthBelow(root: readonly string[], packagePath: string): number {
  const parts = segments(packagePath);
  return parts.length - Math.min(sharedLength(root, parts), parts.length);
}

function moduleDepths(
  entries: readonly PackageEntry[],
  baseline: readonly PackageEntry[],
): ReadonlyMap<PackageEntry, number> {
  const based = Map.groupBy(baseline, moduleOf);
  return new Map(
    [...Map.groupBy(entries, moduleOf)].flatMap(([module, own]) => {
      const root = dominantPrefix(based.get(module) ?? own);
      return own.map((entry): [PackageEntry, number] => [
        entry,
        depthBelow(root, entry.packagePath),
      ]);
    }),
  );
}

export function javaFolderDepthFindings(
  entries: readonly PackageEntry[],
  { analyzerName, thresholds = {}, exceptions, rootEntries = entries }: FolderDepthOptions,
): JavaFinding[] {
  const hand = entries.filter(({ path: file }) => !isGeneratedOutput(file));
  if (hand.length === 0) {
    return [];
  }
  const baseline = rootEntries.filter(({ path: file }) => !isGeneratedOutput(file));
  const depths = moduleDepths(hand, baseline);
  const findings: unknown = callUntyped(folderDepthFindings, hand, {
    analyzerName,
    limit: fieldOf(thresholds, 'folderDepth') ?? FOLDER_DEPTH_DEFAULTS.java,
    exceptions,
    wording: WORDING,
    depthOf: (entry: PackageEntry) => depths.get(entry),
  });
  return findingsOf(findings);
}
