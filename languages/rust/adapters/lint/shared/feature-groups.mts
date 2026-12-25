export type Features = ReadonlyMap<string, string>;

const REPEATED = / \(\*\)| \(proc-macro\)/gu;

export function featureArguments(names: readonly string[]): string[] {
  return [
    'cargo',
    'tree',
    '--prefix',
    'none',
    '--format',
    '{p}\t{f}',
    '--edges',
    'normal,build,dev',
    ...names.flatMap((name) => ['-p', name]),
  ];
}

function featureLines(output: string): readonly (readonly [string, readonly string[]])[] {
  return output
    .replaceAll(REPEATED, '')
    .split(/\r?\n/u)
    .flatMap((line) => {
      const [described = '', features] = line.split('\t');
      const [name = ''] = described.split(' ');
      return features === undefined ? [] : [[name, features.split(',')] as const];
    });
}

export function featuresIn(output: string, members: ReadonlySet<string>): Features {
  const found = new Map<string, Set<string>>();
  for (const [name, features] of featureLines(output).filter(([name]) => members.has(name))) {
    found.set(name, new Set([...(found.get(name) ?? []), ...features]));
  }
  return new Map([...found].map(([name, own]) => [name, [...own].toSorted().join(',')]));
}

type Alone = { readonly name: string; readonly features: Features };

function sameAlone({ features }: Alone, together: Features): boolean {
  return [...features].every(([name, own]) => together.get(name) === own);
}

export function groupOf(
  mine: string,
  names: readonly string[],
  featuresOf: (selection: readonly string[]) => Features,
): readonly string[] {
  const groups: Alone[][] = [];
  const bySize = names
    .map((name) => ({ name, features: featuresOf([name]) }))
    .toSorted((left, right) => right.features.size - left.features.size);
  for (const crate of bySize) {
    const fitting = groups.find((group) => {
      const members = [...group, crate];
      const together = featuresOf(members.map(({ name }) => name).toSorted());
      return members.every((member) => sameAlone(member, together));
    });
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
