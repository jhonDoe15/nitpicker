import path from 'node:path';
import type { Parser } from 'web-tree-sitter';
import { goUnits } from './go-units.mts';
import { topLevelNames, topLevelTypes } from './file-scope.mts';
import type { GoSource, GoUnit, PackageNames } from './types/go-types.mts';

const NO_NAMES: PackageNames = { all: new Set(), types: new Set() };

function packageScopes(parser: Parser, sources: readonly GoSource[]): Map<string, PackageNames> {
  const scopes = new Map<string, PackageNames>();
  for (const { file, text } of sources) {
    const tree = parser.parse(text);
    if (tree !== null) {
      const directory = path.posix.dirname(file);
      const { all, types } = scopes.get(directory) ?? NO_NAMES;
      scopes.set(directory, {
        all: new Set([...all, ...topLevelNames(tree.rootNode)]),
        types: new Set([...types, ...topLevelTypes(tree.rootNode)]),
      });
      tree.delete();
    }
  }
  return scopes;
}

function unitsOfSource(
  parser: Parser,
  { file, text }: GoSource,
  scopes: ReadonlyMap<string, PackageNames>,
): GoUnit[] {
  const tree = parser.parse(text);
  if (tree === null) {
    return [];
  }
  try {
    return goUnits(tree.rootNode, file, scopes.get(path.posix.dirname(file)) ?? NO_NAMES);
  } finally {
    tree.delete();
  }
}

export function goProjectUnits(parser: Parser, sources: readonly GoSource[]): GoUnit[] {
  const scopes = packageScopes(parser, sources);
  return sources.flatMap((source) => unitsOfSource(parser, source, scopes));
}
