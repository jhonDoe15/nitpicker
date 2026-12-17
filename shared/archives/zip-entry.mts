import { fstatSync } from 'node:fs';
import { type DirectoryBytes, fileDirectory, readEntry, type ZipEntry } from './zip-format.mts';
import { entryText, readZip, withHandle } from './zip-entries.mts';

function namedEntry(
  { bytes, count, prefix, base }: DirectoryBytes,
  name: string,
): ZipEntry | undefined {
  const offsets = count > 0 && bytes.length > 0 ? [0] : [];
  for (const offset of offsets) {
    const { entry, next } = readEntry(bytes, { offset, prefix, base });
    if (entry.name === name) {
      return entry;
    }
    if (offsets.length < count && next < bytes.length) {
      offsets.push(next);
    }
  }
  return undefined;
}

export function zipEntryOf(file: string, name: string): string | undefined {
  return withHandle(file, (handle) => {
    const directory = fileDirectory(handle, fstatSync(handle).size);
    if (directory === 'zip64') {
      return readZip(file).text(name);
    }
    const found = namedEntry(directory, name);
    return found === undefined ? undefined : entryText(handle, found);
  });
}
