import { existsSync } from 'node:fs';
import path from 'node:path';
import { filesUnder } from '../../../../../shared/filesystem.mts';
import { outerClass, packageOf } from '../../../ingest/class-names.mts';

const JAVA_SOURCE = '.java';

type SourceFolders = { readonly inside: readonly string[]; readonly outside: readonly string[] };

function classesIn(folders: readonly string[]): Set<string> {
  return new Set(
    folders
      .filter((folder) => existsSync(folder))
      .flatMap((folder) =>
        [...filesUnder(folder)]
          .filter((file) => file.endsWith(JAVA_SOURCE))
          .map((file) => path.relative(folder, file).slice(0, -JAVA_SOURCE.length)),
      )
      .map((name) => name.split(path.sep).join('.')),
  );
}

/** Which classes of a module come only from source folders outside the checked folder. */
export function comesFromOutside({
  inside,
  outside,
}: SourceFolders): (className: string) => boolean {
  const foreign = classesIn(outside);
  if (foreign.size === 0) {
    return () => false;
  }
  const own = classesIn(inside);
  const ownPackages = new Set([...own].map(packageOf));
  const foreignPackages = new Set(
    [...foreign].map(packageOf).filter((name) => !ownPackages.has(name)),
  );
  return (className) => {
    const outer = outerClass(className);
    return !own.has(outer) && (foreign.has(outer) || foreignPackages.has(packageOf(outer)));
  };
}
