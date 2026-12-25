export const WHOLE_TREE = '.';

export function coversScope(outer: string, scope: string): boolean {
  return outer === WHOLE_TREE || outer === scope || scope.startsWith(`${outer}/`);
}

export function isWithinAny(folder: string, outers: readonly string[]): boolean {
  return outers.some((outer) => folder === outer || folder.startsWith(`${outer}/`));
}

function concerns(place: string, scope: string): boolean {
  return coversScope(place, scope) || coversScope(scope, place);
}

/**
 * The indexes of the places whose change can alter what a listing says about `scope`: the folder,
 * what is below it and what is above it. The files of git concern every folder.
 */
export function scopedIndexes(places: readonly string[], scope: string): number[] {
  return places.flatMap((place, index) => (concerns(place, scope) ? [index] : []));
}
