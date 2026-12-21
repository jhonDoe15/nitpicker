import { closeSync, fstatSync, openSync, readFileSync } from 'node:fs';
import {
  bytesAt,
  entriesOf,
  fileDirectory,
  LOCAL_FIELDS,
  type ZipEntry,
  zipDirectory,
  zipEntryBytes,
  zipEntryText,
} from './zip-format.mts';

const MAX_ENTRY_BYTES = 32 * 1024 * 1024;
const ZIP64 = 'zip64';

export type Zip = {
  readonly names: Set<string>;
  text(name: string): string | undefined;
};
export type BinaryZip = {
  readonly names: ReadonlySet<string>;
  bytes(name: string): Buffer | undefined;
};
export type ZipRead =
  | { readonly kind: 'zip'; readonly zip: Zip }
  | { readonly kind: 'unreadable'; readonly error: unknown };

function withHandle<T>(file: string, use: (handle: number) => T): T {
  const handle = openSync(file, 'r');
  try {
    return use(handle);
  } finally {
    closeSync(handle);
  }
}

function entryText(handle: number, entry: ZipEntry): string {
  const header = bytesAt(handle, entry.localOffset, LOCAL_FIELDS.name);
  const length =
    LOCAL_FIELDS.name +
    header.readUInt16LE(LOCAL_FIELDS.nameLength) +
    header.readUInt16LE(LOCAL_FIELDS.extraLength) +
    entry.compressedSize;
  return zipEntryText(bytesAt(handle, entry.localOffset, length), { ...entry, localOffset: 0 });
}

function zipFrom(entries: readonly ZipEntry[], read: (entry: ZipEntry) => string): Zip {
  return {
    names: new Set(entries.map((entry) => entry.name)),
    text(name) {
      const entry = entries.find((candidate) => candidate.name === name);
      return entry === undefined ? undefined : read(entry);
    },
  };
}

function wholeZip(file: string): Zip {
  const buffer = readFileSync(file);
  return zipFrom(zipDirectory(buffer), (entry) => zipEntryText(buffer, entry));
}

/**
 * Reads the entry names of an archive from its central directory alone; `text` reads one entry's
 * data from the file when asked. A zip64 archive is read whole.
 */
export function readZip(file: string): Zip {
  const directory = withHandle(file, (handle) => fileDirectory(handle, fstatSync(handle).size));
  if (directory === ZIP64) {
    return wholeZip(file);
  }
  return zipFrom(entriesOf(directory), (entry) =>
    withHandle(file, (handle) => entryText(handle, entry)),
  );
}

export type CentralDirectory =
  | { readonly kind: 'directory'; readonly bytes: Buffer }
  | { readonly kind: 'zip64' }
  | { readonly kind: 'unreadable'; readonly error: unknown };

/**
 * The central directory of an archive file: every entry's name, CRC-32 and sizes, read without the
 * entry data. A zip64 archive and a file that is not an archive say so instead.
 */
export function centralDirectory(file: string): CentralDirectory {
  try {
    const directory = withHandle(file, (handle) => fileDirectory(handle, fstatSync(handle).size));
    return directory === ZIP64 ? { kind: 'zip64' } : { kind: 'directory', bytes: directory.bytes };
  } catch (error) {
    return { kind: 'unreadable', error };
  }
}

export function readZipOrFailure(file: string): ZipRead {
  try {
    return { kind: 'zip', zip: readZip(file) };
  } catch (error) {
    return { kind: 'unreadable', error };
  }
}

function binaryZipFrom(
  entries: readonly ZipEntry[],
  bytesOf: (entry: ZipEntry) => Buffer | undefined,
): BinaryZip {
  const byName = new Map(entries.map((entry) => [entry.name, entry]));
  return {
    names: new Set(byName.keys()),
    bytes(name) {
      const entry = byName.get(name);
      return entry === undefined ? undefined : bytesOf(entry);
    },
  };
}

function handleBytes(file: string, entry: ZipEntry): Buffer | undefined {
  return withHandle(file, (handle) => {
    const header = bytesAt(handle, entry.localOffset, LOCAL_FIELDS.name);
    const length =
      LOCAL_FIELDS.name +
      header.readUInt16LE(LOCAL_FIELDS.nameLength) +
      header.readUInt16LE(LOCAL_FIELDS.extraLength) +
      entry.compressedSize;
    return zipEntryBytes(
      bytesAt(handle, entry.localOffset, length),
      { ...entry, localOffset: 0 },
      MAX_ENTRY_BYTES,
    );
  });
}

/**
 * Reads the entry names of an archive from its central directory; `bytes` inflates one entry's data when asked.
 * A zip64 archive is read whole.
 */
export function readBinaryZip(file: string): BinaryZip {
  const directory = withHandle(file, (handle) => fileDirectory(handle, fstatSync(handle).size));
  if (directory === ZIP64) {
    const whole = readFileSync(file);
    return binaryZipFrom(zipDirectory(whole), (entry) =>
      zipEntryBytes(whole, entry, MAX_ENTRY_BYTES),
    );
  }
  return binaryZipFrom(entriesOf(directory), (entry) => handleBytes(file, entry));
}
