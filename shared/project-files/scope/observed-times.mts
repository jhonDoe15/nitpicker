import { numberOr, textOf } from '../../values/readers.mts';
import { isRacy, timeOf } from '../folders/entry-digests.mts';
import type { StampedListing } from '../stored/stored-listings.mts';
import { isWithinAny, scopedIndexes } from './scoped-paths.mts';

const UNSETTLED_TIME = -2;

/** The times of the stamped paths that concern one folder, by index, and when the look began. */
export type Observed = {
  readonly startedAt: number;
  readonly times: ReadonlyMap<number, number>;
};

export function observedNow(entry: StampedListing, scope: string): Observed {
  const startedAt = Date.now();
  const indexes = scopedIndexes(entry.places, scope);
  return {
    startedAt,
    times: new Map(indexes.map((index) => [index, timeOf(textOf(entry.paths[index]))])),
  };
}

export function changedIndexes(entry: StampedListing, { times }: Observed): Set<number> {
  const changed = [...times].filter(
    ([index, time]) => time !== entry.times[index] || isRacy(time, entry.stampedAt),
  );
  return new Set(changed.map(([index]) => index));
}

/** The time of a path nobody looked at stays the stamped one, unless a change could hide behind it. */
function timesAfter(entry: StampedListing, { times }: Observed): number[] {
  return entry.times.map((stampedTime, index) => {
    const kept = isRacy(stampedTime, entry.stampedAt) ? UNSETTLED_TIME : stampedTime;
    return numberOr(times.get(index), kept);
  });
}

/** The same listing with the times just seen, for folders whose time moved while their entries did not. */
export function retimed(entry: StampedListing, observed: Observed): StampedListing {
  return { ...entry, times: timesAfter(entry, observed), stampedAt: observed.startedAt };
}

export type KeptStamps = Pick<StampedListing, 'folders' | 'digests' | 'paths' | 'times'>;

/** The stamps of a listing that stay valid when `folders` are listed again. */
export function withoutFolders(entry: StampedListing, folders: readonly string[]): KeptStamps {
  const isKept = entry.places.map((place) => !isWithinAny(place, folders));
  return {
    folders: entry.folders.filter((_, index) => isKept[index]),
    digests: entry.digests.filter((_, index) => isKept[index]),
    paths: entry.paths.filter((_, index) => isKept[index]),
    times: entry.times.filter((_, index) => isKept[index]),
  };
}
