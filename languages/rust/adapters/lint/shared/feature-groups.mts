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

export function featuresIn(output: string, members: ReadonlySet<string>): Features {
  const found = new Map<string, Set<string>>();
  for (const line of output.replaceAll(REPEATED, '').split(/\r?\n/u)) {
    const [described = '', features] = line.split('\t');
    const [name = ''] = described.split(' ');
    if (features !== undefined && members.has(name)) {
      const own = found.get(name) ?? new Set<string>();
      found.set(name, own);
      for (const feature of features.split(',')) {
        own.add(feature);
      }
    }
  }
  return new Map([...found].map(([name, own]) => [name, [...own].toSorted().join(',')]));
}

function sameAlone(alone: Features, together: Features): boolean {
  return [...alone].every(([name, features]) => together.get(name) === features);
}

export function groupOf(
  mine: string,
  names: readonly string[],
  featuresOf: (selection: readonly string[]) => Features,
): readonly string[] {
  const alone = new Map(names.map((name) => [name, featuresOf([name])]));
  const size = (name: string) => alone.get(name)?.size ?? 0;
  const groups: string[][] = [];
  const bySize = names.toSorted(
    (left, right) => size(right) - size(left) || (left < right ? -1 : 1),
  );
  for (const name of bySize) {
    const fitting = groups.find((group) => {
      const selection = [...group, name];
      const together = featuresOf(selection.toSorted());
      return selection.every((member) => sameAlone(alone.get(member) ?? new Map(), together));
    });
    if (fitting === undefined) {
      groups.push([name]);
    } else {
      fitting.push(name);
    }
  }
  return (groups.find((group) => group.includes(mine)) ?? [mine]).toSorted();
}
