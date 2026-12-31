export type Features = ReadonlyMap<string, string>;

const REPEATED = / \(\*\)| \(proc-macro\)/gu;
const DEPTH_AND_NAME = /^(\d+)(\S*)/u;

export function featureArguments(names: readonly string[]): string[] {
  return [
    'cargo',
    'tree',
    '--prefix',
    'depth',
    '--format',
    '{p}\t{f}',
    '--edges',
    'normal,build,dev',
    ...names.flatMap((name) => ['-p', name]),
  ];
}

type Line = { readonly depth: number; readonly name: string; readonly features: readonly string[] };

function featureLines(output: string): readonly Line[] {
  return output
    .replaceAll(REPEATED, '')
    .split(/\r?\n/u)
    .flatMap((line) => {
      const [described = '', features] = line.split('\t');
      const [, depth, name = ''] = DEPTH_AND_NAME.exec(described) ?? [];
      return features === undefined
        ? []
        : [{ depth: Number(depth), name, features: features.split(',') }];
    });
}

export function featuresIn(output: string, members: ReadonlySet<string>): Features {
  const found = new Map<string, Set<string>>();
  const above: string[] = [];
  const parents: ReadonlySet<unknown> = members;
  for (const { depth, name, features } of featureLines(output)) {
    above[depth] = name;
    if (members.has(name) || parents.has(above[depth - 1])) {
      found.set(name, new Set([...(found.get(name) ?? []), ...features]));
    }
  }
  return sortedFeatures(found);
}

export function sortedFeatures(found: ReadonlyMap<string, Set<string>>): Features {
  return new Map([...found].map(([name, own]) => [name, [...own].toSorted().join(',')]));
}

export type Alone = { readonly name: string; readonly features: Features };

function sameAlone({ features }: Alone, together: Features): boolean {
  return [...features].every(([name, own]) => together.get(name) === own);
}

function conflicting(left: Features, right: Features): boolean {
  for (const [name, features] of right) {
    if (left.has(name) && left.get(name) !== features) {
      return true;
    }
  }
  return false;
}

type FeaturesOf = (selection: readonly string[]) => Features;

function fits(group: readonly Alone[], crate: Alone, featuresOf: FeaturesOf | undefined): boolean {
  if (group.some((member) => conflicting(member.features, crate.features))) {
    return false;
  }
  if (featuresOf === undefined) {
    return true;
  }
  const members = [...group, crate];
  const together = featuresOf(members.map(({ name }) => name).toSorted());
  return members.every((member) => sameAlone(member, together));
}

export function groupOf(
  mine: string,
  alone: readonly Alone[],
  featuresOf: FeaturesOf | undefined,
): readonly string[] {
  const groups: Alone[][] = [];
  const bySize = alone.toSorted((left, right) => right.features.size - left.features.size);
  for (const crate of bySize) {
    const fitting = groups.find((group) => fits(group, crate, featuresOf));
    if (fitting === undefined) {
      groups.push([crate]);
    } else {
      fitting.push(crate);
    }
  }
  return groups
    .map((group) => group.map(({ name }) => name))
    .filter((group) => group.includes(mine))
    .flat()
    .toSorted();
}
