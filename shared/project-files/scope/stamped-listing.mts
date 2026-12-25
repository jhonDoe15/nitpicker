import { numberOr } from '../../values/readers.mts';
import { isRacy, stampedDigest, timeOf } from '../folders/entry-digests.mts';
import type { TreeListing } from '../project-files-types.mts';
import { absoluteIn, type StampedListing, stampedPlaces } from '../stored/stored-listings.mts';
import type { KeptStamps } from './observed-times.mts';

type Listed = {
  readonly tree: TreeListing;
  readonly startedAt: number;
  readonly folders: readonly string[];
  readonly rootFolders: string[];
  readonly kept?: KeptStamps;
};

function valuesByKey<Value>(
  keys: readonly string[],
  values: readonly Value[],
): ReadonlyMap<string, Value | undefined> {
  return new Map(keys.map((key, index) => [key, values[index]]));
}

/** Stamps a listing, taking over the times and digests of `kept` for the paths it still has. */
export function stamped(top: string, listed: Listed): StampedListing {
  const { tree, startedAt, rootFolders, kept } = listed;
  const folders = [...new Set(listed.folders)];
  const { paths, places } = stampedPlaces(top, tree, folders);
  const knownTimes = valuesByKey(kept?.paths ?? [], kept?.times ?? []);
  const knownDigests = valuesByKey(kept?.folders ?? [], kept?.digests ?? []);
  const times = paths.map((file) => knownTimes.get(file) ?? timeOf(file));
  const digests = folders.map((folder, index) => {
    const time = numberOr(times[index], -1);
    return (
      knownDigests.get(folder) ??
      stampedDigest({
        folder: absoluteIn(top, folder),
        time,
        isSettled: !isRacy(time, startedAt),
      })
    );
  });
  return {
    tree,
    folders,
    digests,
    rootFolders,
    paths,
    places,
    times,
    stampedAt: startedAt,
    listedAt: startedAt,
  };
}
