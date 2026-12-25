import { readFileSync, writeFileSync } from 'node:fs';
import { fieldOf, parseJson, textOf } from '../../values/readers.mts';
import type { TreeListing } from '../project-files-types.mts';

export const SEEDED_TREE_VARIABLE = 'NITPICKER_PROJECT_FILES_TREE';

type Seeded = { readonly top: string; readonly tree: TreeListing };

const source: { file: string | undefined; seeded: Seeded | undefined } = {
  file: undefined,
  seeded: undefined,
};

function recordOf(line: string): { kind: string; value: string } {
  const record = parseJson(line);
  return { kind: textOf(fieldOf(record, 'kind')), value: textOf(fieldOf(record, 'value')) };
}

function readSeed(file: string): Seeded {
  const records = readFileSync(file, 'utf8')
    .split(/\r\n|\r|\n/u)
    .filter((line) => line.length > 0)
    .map(recordOf);
  function valuesOf(kind: string): string[] {
    return records.filter((record) => record.kind === kind).map((record) => record.value);
  }
  return {
    top: valuesOf('top')[0] ?? '',
    tree: {
      files: valuesOf('file'),
      links: new Set(valuesOf('link')),
      submodules: new Set(valuesOf('submodule')),
      gitPaths: valuesOf('gitPath'),
    },
  };
}

export function seedTreesFrom(file: string | undefined): void {
  source.file = file;
  source.seeded = undefined;
}

export function seededTree(top: string): TreeListing | undefined {
  if (source.file === undefined) {
    return undefined;
  }
  source.seeded ??= readSeed(source.file);
  return source.seeded.top === top ? source.seeded.tree : undefined;
}

function seedText(top: string, tree: TreeListing): string {
  const lists: [string, Iterable<string>][] = [
    ['top', [top]],
    ['file', tree.files],
    ['link', tree.links],
    ['submodule', tree.submodules],
    ['gitPath', tree.gitPaths],
  ];
  return lists
    .flatMap(([kind, values]) => [...values].map((value) => `${JSON.stringify({ kind, value })}\n`))
    .join('');
}

export function writeTreeSeed(
  top: string,
  tree: TreeListing,
  file: string,
): Record<string, string> {
  writeFileSync(file, seedText(top, tree));
  return { [SEEDED_TREE_VARIABLE]: file };
}
