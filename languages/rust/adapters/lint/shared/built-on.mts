const NODE = /^(\d+)(\S+)/u;

export function treeArguments(names: readonly string[]): string[] {
  const selection = names.flatMap((name) => ['-p', name]);
  return ['cargo', 'tree', '--prefix', 'depth', '--edges', 'normal,build,dev', ...selection];
}

function dependenciesIn(tree: string): ReadonlyMap<string, ReadonlySet<string>> {
  const found = new Map<string, Set<string>>();
  const above: string[] = [];
  for (const line of tree.split(/\r?\n/u)) {
    const [, depth, name] = NODE.exec(line) ?? [];
    if (name !== undefined) {
      above[Number(depth)] = name;
      const parent = above[Number(depth) - 1];
      if (parent !== undefined) {
        found.set(parent, (found.get(parent) ?? new Set()).add(name));
      }
    }
  }
  return found;
}

export function membersUnder(
  tree: string,
  name: string,
  members: ReadonlySet<string>,
): ReadonlySet<string> {
  const dependencies = dependenciesIn(tree);
  const reached = new Set([name]);
  for (const from of reached) {
    for (const dependency of dependencies.get(from) ?? []) {
      reached.add(dependency);
    }
  }
  return new Set([...reached].filter((each) => members.has(each)));
}
