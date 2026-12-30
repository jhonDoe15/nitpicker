import { addToGroup } from '../../../lists/lists.mts';
import path from 'node:path';
import { FAMILY_RULE_IDS } from '../../../project-rules/families/family-rules.mts';
import { hash } from '../../finding-parts.mts';
import { listedUpTo } from '../../../text-order/listed-up-to.mts';
import { byText } from '../../../text-order/by-text.mts';
import type { Finding } from '../../../values/findings.mts';
import type { ReuseDefinition, ReuseModule } from '../../facts/typed/reuse-module-types.mts';
import type { FamilyFinding } from '../typed/family-types.mts';
import { familyBuckets } from './family-buckets.mts';
import { memberReading, neutralBags, type MemberReading } from './member-bodies.mts';
import { bagSimilarity, memberKeys, neutralToken, pathWords } from './member-keys.mts';

const RULE = FAMILY_RULE_IDS.parallelModules;
const MIN_MODULES = 3;
const MIN_PARTS = 4;
const MIN_CODE_PARTS = 2;
const MIN_CODE_TOKENS = 20;
const MIN_CODE_SIMILARITY = 0.65;
const FAMILY_SIZE = {
  modules: MIN_MODULES,
  maxModules: 64,
  parts: MIN_PARTS,
  codeParts: MIN_CODE_PARTS,
};
const LISTED = 3;
const ROUTE_SETTINGS = new Set([
  'dynamic',
  'dynamicParams',
  'revalidate',
  'fetchCache',
  'runtime',
  'preferredRegion',
  'maxDuration',
  'metadata',
  'viewport',
  'config',
]);
const GROUPS: Readonly<Record<string, string>> = {
  function: 'code',
  class: 'code',
  type: 'shape',
  interface: 'shape',
  enum: 'shape',
};

type Member = {
  readonly file: string;
  readonly folder: string;
  readonly words: ReadonlySet<string>;
  readonly group: string;
  readonly definition: ReuseDefinition;
};
export type Cluster = {
  readonly key: string;
  readonly members: readonly Member[];
  readonly files: Set<string>;
};
export type Family = { readonly files: readonly string[]; readonly shared: readonly Cluster[] };

function groupOf({ kind, entry, exported, name, tokens }: ReuseDefinition): string | undefined {
  if (entry || (exported && ROUTE_SETTINGS.has(name))) {
    return undefined;
  }
  const group = kind === 'const' ? 'value' : GROUPS[kind];
  return group === 'code' && tokens.length < MIN_CODE_TOKENS ? undefined : group;
}

function keyedMembers({ path: file, definitions }: ReuseModule): [string, Member][] {
  const words = pathWords(file);
  const folder = path.posix.dirname(file);
  return definitions.flatMap((definition) => {
    const group = groupOf(definition);
    return group === undefined
      ? []
      : memberKeys(definition.name, words).map((key): [string, Member] => [
          JSON.stringify([group, key]),
          { file, folder, words, group, definition },
        ]);
  });
}

function buckets(modules: readonly ReuseModule[]): Map<string, Member[]> {
  const grouped = new Map<string, Member[]>();
  for (const [key, member] of modules.flatMap(keyedMembers)) {
    addToGroup(grouped, key, member);
  }
  return grouped;
}

function canMatch(left: Member, right: Member): boolean {
  const leftLength = left.definition.tokens.length;
  const rightLength = right.definition.tokens.length;
  const shorter = Math.min(leftLength, rightLength);
  const longer = Math.max(leftLength, rightLength);
  const bound = (2 * shorter) / (shorter + longer);
  const sized = left.group === 'code' ? bound >= MIN_CODE_SIMILARITY : shorter === longer;
  return left.folder !== right.folder && sized;
}

function hasSameTokens(left: Member, right: Member, { bodyOf, ownOf }: MemberReading): boolean {
  const { words: leftOwn } = ownOf(left, right);
  const { words: rightOwn } = ownOf(right, left);
  const others = bodyOf(right.definition).tokens;
  return bodyOf(left.definition).tokens.every((token, index) => {
    const other = others[index];
    return other !== undefined && neutralToken(token, leftOwn) === neutralToken(other, rightOwn);
  });
}

function sameness(reading: MemberReading): (left: Member, right: Member) => boolean {
  const bags = neutralBags(reading);
  return (left, right) => {
    if (!canMatch(left, right)) {
      return false;
    }
    return left.group === 'code'
      ? bagSimilarity(bags(left, right), bags(right, left)) >= MIN_CODE_SIMILARITY
      : hasSameTokens(left, right, reading);
  };
}

function component(
  start: Member,
  isLinked: (member: Member, other: Member) => boolean,
  { members, seen }: { readonly members: readonly Member[]; readonly seen: Set<Member> },
): Member[] {
  const found = [start];
  seen.add(start);
  for (const member of found) {
    const next = members.filter((other) => !seen.has(other) && isLinked(member, other));
    for (const other of next) {
      seen.add(other);
      found.push(other);
    }
  }
  return found;
}

function components(members: readonly Member[], reading: MemberReading): Member[][] {
  const isLinked = sameness(reading);
  const seen = new Set<Member>();
  return members.flatMap((member) =>
    seen.has(member) ? [] : [component(member, isLinked, { members, seen })],
  );
}

function bucketClusters(
  key: string,
  members: readonly Member[],
  reading: MemberReading,
): Cluster[] {
  return components(members, reading)
    .map((clustered) => ({
      key,
      members: clustered,
      files: new Set(clustered.map(({ file }) => file)),
    }))
    .filter(({ files }) => files.size >= MIN_MODULES);
}

function partsIn(file: string, shared: readonly Cluster[]): ReuseDefinition[] {
  const definitions = shared
    .flatMap(({ members }) => members)
    .filter(({ file: memberFile }) => memberFile === file)
    .map(({ definition }) => definition);
  return [...new Set(definitions)];
}

function isFamily(files: readonly string[], shared: readonly Cluster[]): boolean {
  const [anchor = ''] = files;
  const parts = partsIn(anchor, shared);
  const code = parts.filter((part) => GROUPS[part.kind] === 'code');
  const folders = new Set(files.map((file) => path.posix.dirname(file)));
  return (
    folders.size === files.length && parts.length >= MIN_PARTS && code.length >= MIN_CODE_PARTS
  );
}

export function families(clusters: readonly Cluster[]): Family[] {
  const byFile = Map.groupBy(
    clusters.flatMap((cluster) => [...cluster.files].map((file) => ({ file, cluster }))),
    ({ file }) => file,
  );
  const found = new Map<string, Family>();
  for (const { files: clusterFiles } of clusters) {
    const files = [...clusterFiles].sort(byText);
    const key = JSON.stringify(files);
    const [anchor = ''] = files;
    const shared = (byFile.get(anchor) ?? [])
      .map(({ cluster }) => cluster)
      .filter((cluster) => files.every((file) => cluster.files.has(file)));
    if (!found.has(key) && isFamily(files, shared)) {
      found.set(key, { files, shared });
    }
  }
  return [...found.values()];
}

export function isBetter(candidate: Family, current: Family | undefined): boolean {
  return (
    current === undefined ||
    candidate.files.length > current.files.length ||
    (candidate.files.length === current.files.length &&
      candidate.shared.length > current.shared.length)
  );
}

function familyFinding(file: string, family: Family, finding: FamilyFinding): Finding[] {
  const parts = partsIn(file, family.shared).toSorted((left, right) => left.line - right.line);
  const names = [...new Set(parts.map(({ name }) => `\`${name}\``))];
  const others = family.files.filter((other) => other !== file);
  const keys = [...new Set(family.shared.map(({ key }) => key))].sort(byText);
  return finding({
    rule: RULE,
    path: file,
    identity: `parallel-modules:${hash(keys.join('\0'))}`,
    line: parts[0]?.line,
    message: [
      `This module repeats ${String(names.length)} parts of ${listedUpTo(others, LISTED)}`,
      `(${listedUpTo(names, LISTED)}), with renamed names or reordered statements.`,
      'Move the shared parts into one module that takes the parts that differ as parameters.',
    ].join(' '),
  });
}

function bestFamilies(found: readonly Family[]): Map<string, Family> {
  const best = new Map<string, Family>();
  for (const [file, family] of found.flatMap((candidate) =>
    candidate.files.map((file) => [file, candidate] as const),
  )) {
    if (isBetter(family, best.get(file))) {
      best.set(file, family);
    }
  }
  return best;
}

export function parallelModuleFindings(
  modules: readonly ReuseModule[],
  finding: FamilyFinding,
): Finding[] {
  const sorted = modules.toSorted((left, right) => byText(left.path, right.path));
  const reading = memberReading();
  const clusters = familyBuckets(buckets(sorted), FAMILY_SIZE).flatMap(([key, members]) =>
    bucketClusters(key, members, reading),
  );
  const best = bestFamilies(families(clusters));
  return [...best]
    .sort(([left], [right]) => byText(left, right))
    .flatMap(([file, family]) => familyFinding(file, family, finding));
}
