import { type Place, type PlacedFile, placeTitle } from '../places.mts';

type RestOptions = { readonly showCommand: string; readonly room: number };
type HiddenFile = { readonly path: string; readonly count: number; readonly names: string };

const LISTED_FILES = 12;
const LISTED_NAMES = 4;

function namesOf(places: readonly Place[]): string {
  const names = [...new Set(places.flatMap((place) => placeTitle(place) ?? []))];
  const more = names.length - LISTED_NAMES;
  return names.length === 0
    ? ''
    : ` in ${names.slice(0, LISTED_NAMES).join(', ')}${more > 0 ? ` and ${String(more)} more` : ''}`;
}

function hiddenFiles(
  files: readonly PlacedFile[],
  hidden: ReadonlyMap<Place, number>,
): HiddenFile[] {
  return files.flatMap(({ path, places }) => {
    const left = places.filter((place) => hidden.get(place) !== 0);
    const count = left.reduce(
      (total, place) => total + (hidden.get(place) ?? place.entries.length),
      0,
    );
    return count === 0 ? [] : [{ path, count, names: namesOf(left) }];
  });
}

function totalOf(files: readonly HiddenFile[]): number {
  return files.reduce((total, { count }) => total + count, 0);
}

function moreFiles(files: readonly HiddenFile[]): string[] {
  const noun = files.length === 1 ? 'file' : 'files';
  return files.length === 0
    ? []
    : [`    … and ${String(files.length)} more ${noun} (${String(totalOf(files))})`];
}

export function restLines(
  files: readonly PlacedFile[],
  hidden: ReadonlyMap<Place, number>,
  { showCommand, room }: RestOptions,
): string[] {
  const rest = hiddenFiles(files, hidden);
  if (rest.length === 0) {
    return [];
  }
  const intro = `  Not shown, to keep this report short: ${String(totalOf(rest))} more. Print a file's findings with: ${showCommand} --path <file>`;
  let left = room - intro.length - (moreFiles(rest)[0] ?? '').length;
  const rows: string[] = [];
  for (const { path, count, names } of rest.slice(0, LISTED_FILES)) {
    const short = `    ${path}: ${String(count)}`;
    const row = short.length + names.length < left ? `${short}${names}` : short;
    if (row.length >= left) {
      break;
    }
    rows.push(row);
    left -= row.length + 1;
  }
  return [intro, ...rows, ...moreFiles(rest.slice(rows.length))];
}
