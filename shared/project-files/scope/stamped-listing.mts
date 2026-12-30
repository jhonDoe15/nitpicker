import { numberOr } from '../../values/readers.mts';
import { isRacy, stampedDigest, timeOf } from '../folders/entry-digests.mts';
import type { ReadFolders } from '../folders/walked-folders.mts';
import type { TreeListing } from '../project-files-types.mts';
import { absoluteIn, type StampedListing, stampedPlaces } from '../stored/stored-listings.mts';
import type { KeptStamps } from './observed-times.mts';

type Listed = {
  readonly tree: TreeListing;
  readonly startedAt: number;
  readonly folders: readonly string[];
  readonly rootFolders: string[];
  readonly kept?: KeptStamps;
  readonly read?: Pick<ReadFolders, 'get'>;
};

function valuesByKey<Value>(
  keys: readonly string[],
  values: readonly Value[],
): ReadonlyMap<string, Value | undefined> {
  return new Map(keys.map((key, index) => [key, values[index]]));
}

const NOTHING_KEPT: KeptStamps = { folders: [], digests: [], paths: [], times: [] };

/** Stamps a listing, taking over the times and digests of `kept` for the paths it still has. */
export function stamped(top: string, listed: Listed): StampedListing {
  const { tree, startedAt, rootFolders, kept = NOTHING_KEPT, read } = listed;
  const folders = [...new Set(listed.folders)];
  const { paths, places } = stampedPlaces(top, tree, folders);
  const knownTimes = valuesByKey(kept.paths, kept.times);
  const knownDigests = valuesByKey(kept.folders, kept.digests);
  const times = paths.map((file) => knownTimes.get(file) ?? timeOf(file));
  function newDigest(folder: string, index: number): string {
    const time = numberOr(times[index], -1);
    const isSettled = !isRacy(time, startedAt);
    return stampedDigest({
      folder: absoluteIn(top, folder),
      time,
      isSettled,
      entries: read?.get(folder),
    });
  }
  const digests = folders.map(
    (folder, index) => knownDigests.get(folder) ?? newDigest(folder, index),
  );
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
