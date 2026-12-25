import type { NearPair } from '../near-types.mts';

const VERSION = /\d+(?:[._]\d+)*$/u;
const VERSION_LETTER = /(?:^|[-_.])v$/iu;
const SEPARATORS = /[._]/gu;
const SOURCE_FOLDER = 'src';

type Versions = { readonly stem: string; readonly left: string; readonly right: string };
type Place = Versions & { readonly holdsModule: boolean };

function versionsOf(left: string, right: string): Versions | undefined {
  const stem = left.replace(VERSION, '');
  const isVersioned = stem !== left && stem !== right && stem === right.replace(VERSION, '');
  return isVersioned
    ? { stem, left: left.slice(stem.length), right: right.slice(stem.length) }
    : undefined;
}

function isVersion({ stem, left, right, holdsModule }: Place): boolean {
  return (
    VERSION_LETTER.test(stem) ||
    [left, right].some((version) => version.search(SEPARATORS) !== -1) ||
    (stem !== '' && holdsModule)
  );
}

function digitsOf({ left, right }: Place): string {
  return `${left}|${right}`.replaceAll(SEPARATORS, '');
}

export function isOtherVersion([here, other]: NearPair): boolean {
  const left = here.file.split('/');
  const right = other.file.split('/');
  if (left.length !== right.length || left.at(-1) !== right.at(-1)) {
    return false;
  }
  const source = left.lastIndexOf(SOURCE_FOLDER);
  const differing = left.flatMap((folder, index) =>
    folder === right[index] ? [] : [{ index, versions: versionsOf(folder, String(right[index])) }],
  );
  const places = differing.flatMap(({ index, versions }) =>
    versions === undefined ? [] : [{ ...versions, holdsModule: index < source }],
  );
  return (
    places.length === differing.length &&
    places.some(isVersion) &&
    new Set(places.map(digitsOf)).size === 1
  );
}
