import { readFileSync, renameSync, writeFileSync } from 'node:fs';
import { fieldOf, parseJson, textOf } from '../../values/readers.mts';
import type { TreeListing } from '../project-files-types.mts';

export const SEEDED_TREE_VARIABLE = 'NITPICKER_PROJECT_FILES_TREE';

const UNLISTED = 'unlisted';

type Load = (top: string) => TreeListing | undefined;
type Seeded = { readonly top: string; readonly tree: TreeListing | undefined };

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
  const unlisted = valuesOf(UNLISTED)[0];
  if (unlisted !== undefined) {
    return { top: unlisted, tree: undefined };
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

function seedText(top: string, tree: TreeListing): string {
  const lists: [string, Iterable<string>][] = [
    ['top', [top]],
    ['file', tree.files],
    ['link', tree.links],
    ['submodule', tree.submodules],
    ['gitPath', tree.gitPaths],
  ];
  return lists
    .flatMap(([kind, values]) => [...values].map((value) => recordText(kind, value)))
    .join('');
}

function recordText(kind: string, value: string): string {
  return `${JSON.stringify({ kind, value })}\n`;
}

/** A seed that names the repository only. The first process that asks for its files lists them and fills it in. */
export function writeUnlistedSeed(top: string, file: string): Record<string, string> {
  writeFileSync(file, recordText(UNLISTED, top));
  return { [SEEDED_TREE_VARIABLE]: file };
}

function listed(top: string, file: string, load: Load): Seeded {
  const tree = load(top);
  if (tree !== undefined) {
    const written = `${file}.${String(process.pid)}`;
    writeTreeSeed(top, tree, written);
    renameSync(written, file);
  }
  return { top, tree };
}

export function seededTree(top: string, load: Load): TreeListing | undefined {
  const { file } = source;
  if (file === undefined) {
    return undefined;
  }
  source.seeded ??= readSeed(file);
  if (source.seeded.top !== top) {
    return undefined;
  }
  source.seeded = source.seeded.tree === undefined ? listed(top, file, load) : source.seeded;
  return source.seeded.tree;
}

export function writeTreeSeed(
  top: string,
  tree: TreeListing,
  file: string,
): Record<string, string> {
  writeFileSync(file, seedText(top, tree));
  return { [SEEDED_TREE_VARIABLE]: file };
}
