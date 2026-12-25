import type { ChangedFile } from '../../line-types.mts';

export function changedFile(changes: ReadonlyMap<string, ChangedFile>, name: string): ChangedFile {
  const file = changes.get(name);
  if (file === undefined) {
    throw new Error(`${name} has no changed lines`);
  }
  return file;
}
