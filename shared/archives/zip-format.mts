import { readSync } from 'node:fs';
import { inflateRawSync } from 'node:zlib';

const END_OF_DIRECTORY = 0x06054b50;
const END_SIZE = 22;
const ZIP64_LOCATOR = 0x07064b50;
const ZIP64_LOCATOR_SIZE = 20;
const ZIP64_END = 0x06064b50;
const ZIP64_END_SIZE = 56;
const DIRECTORY_ENTRY = 0x02014b50;
const LOCAL_HEADER = 0x04034b50;
const ZIP64_EXTRA = 0x0001;
const MAX_COMMENT = 0xffff;
const MAX_TRAILING = 0x10000;
const WIDE = 0xffffffff;
const STORED = 0;
const DEFLATED = 8;
const U64 = 8;
const EXTRA_HEADER = 4;
const END_FIELDS = { entryCount: 10, directorySize: 12, directoryStart: 16, commentLength: 20 };
const ZIP64_LOCATOR_FIELDS = { endOffset: 8 };
const ZIP64_END_FIELDS = { entryCount: 32, directoryStart: 48 };
const ENTRY_FIELDS = {
  method: 10,
  compressedSize: 20,
  size: 24,
  nameLength: 28,
  extraLength: 30,
  commentLength: 32,
  localOffset: 42,
  name: 46,
};
export const LOCAL_FIELDS = { nameLength: 26, extraLength: 28, name: 30 };

export type ZipEntry = {
  readonly name: string;
  readonly method: number;
  readonly compressedSize: number;
  readonly localOffset: number;
};
type ExtraField = { readonly id: number; readonly start: number; readonly size: number };
type DirectoryLocation = {
  readonly start: number;
  readonly count: number;
  readonly prefix: number;
};

function endRecordFits(buffer: Buffer, offset: number): boolean {
  return (
    buffer.readUInt32LE(offset) === END_OF_DIRECTORY &&
    offset + END_SIZE + buffer.readUInt16LE(offset + END_FIELDS.commentLength) <= buffer.length
  );
}

function isEndOfDirectory(buffer: Buffer, offset: number): boolean {
  return (
    offset + END_SIZE + buffer.readUInt16LE(offset + END_FIELDS.commentLength) === buffer.length
  );
}

const END_SIGNATURE = Buffer.from([0x50, 0x4b, 0x05, 0x06]);

function signaturesBack(
  buffer: Buffer,
  { last, first }: { last: number; first: number },
): number[] {
  const found: number[] = [];
  const pending = last < first ? [] : [last];
  for (const from of pending) {
    const at = buffer.lastIndexOf(END_SIGNATURE, from);
    if (at >= first) {
      found.push(at);
      pending.push(...(at > first ? [at - 1] : []));
    }
  }
  return found;
}

function endOfDirectory(buffer: Buffer): number {
  const last = buffer.length - END_SIZE;
  const first = Math.max(0, last - MAX_COMMENT - MAX_TRAILING);
  const fitting = signaturesBack(buffer, { last, first }).filter((offset) =>
    endRecordFits(buffer, offset),
  );
  const offset = fitting.find((candidate) => isEndOfDirectory(buffer, candidate)) ?? fitting[0];
  if (offset === undefined) {
    throw new Error('not a zip archive: no end of central directory record');
  }
  return offset;
}

function zip64Directory(buffer: Buffer, locator: number): DirectoryLocation {
  const recorded = Number(buffer.readBigUInt64LE(locator + ZIP64_LOCATOR_FIELDS.endOffset));
  const zip64End = [recorded, locator - ZIP64_END_SIZE].find(
    (offset) => offset >= 0 && offset < locator && buffer.readUInt32LE(offset) === ZIP64_END,
  );
  if (zip64End === undefined) {
    throw new Error('zip64 archive without a zip64 end of central directory record');
  }
  const prefix = zip64End - recorded;
  return {
    start: Number(buffer.readBigUInt64LE(zip64End + ZIP64_END_FIELDS.directoryStart)),
    count: Number(buffer.readBigUInt64LE(zip64End + ZIP64_END_FIELDS.entryCount)),
    prefix,
  };
}

function directoryStart(buffer: Buffer): DirectoryLocation {
  const end = endOfDirectory(buffer);
  const locator = end - ZIP64_LOCATOR_SIZE;
  if (locator >= 0 && buffer.readUInt32LE(locator) === ZIP64_LOCATOR) {
    return zip64Directory(buffer, locator);
  }
  const size = buffer.readUInt32LE(end + END_FIELDS.directorySize);
  const start = buffer.readUInt32LE(end + END_FIELDS.directoryStart);
  const count = buffer.readUInt16LE(end + END_FIELDS.entryCount);
  return { start, count, prefix: end - size - start };
}

function extraFields(
  buffer: Buffer,
  { offset, end }: { offset: number; end: number },
): ExtraField[] {
  const starts = [offset];
  const fields: ExtraField[] = [];
  for (const start of starts) {
    if (start + EXTRA_HEADER <= end) {
      const size = buffer.readUInt16LE(start + 2);
      fields.push({ id: buffer.readUInt16LE(start), start: start + EXTRA_HEADER, size });
      starts.push(start + EXTRA_HEADER + size);
    }
  }
  return fields;
}

function zip64Values(buffer: Buffer, range: { offset: number; end: number }): number[] {
  const field = extraFields(buffer, range).find(({ id }) => id === ZIP64_EXTRA);
  return field === undefined
    ? []
    : Array.from({ length: Math.floor(field.size / U64) }, (_, index) =>
        Number(buffer.readBigUInt64LE(field.start + U64 * index)),
      );
}

export function readEntry(
  buffer: Buffer,
  { offset, prefix, base = 0 }: { offset: number; prefix: number; base?: number },
): { entry: ZipEntry; next: number } {
  if (buffer.readUInt32LE(offset) !== DIRECTORY_ENTRY) {
    throw new Error(`broken zip central directory at byte ${String(base + offset)}`);
  }
  const nameLength = buffer.readUInt16LE(offset + ENTRY_FIELDS.nameLength);
  const extraLength = buffer.readUInt16LE(offset + ENTRY_FIELDS.extraLength);
  const extraStart = offset + ENTRY_FIELDS.name + nameLength;
  const wide = zip64Values(buffer, { offset: extraStart, end: extraStart + extraLength });
  const [, compressedSize = Number.NaN, localOffset = Number.NaN] = [
    ENTRY_FIELDS.size,
    ENTRY_FIELDS.compressedSize,
    ENTRY_FIELDS.localOffset,
  ]
    .map((field) => buffer.readUInt32LE(offset + field))
    .map((value) => (value === WIDE ? (wide.shift() ?? Number.NaN) : value));
  return {
    entry: {
      name: buffer.toString('utf8', offset + ENTRY_FIELDS.name, extraStart),
      method: buffer.readUInt16LE(offset + ENTRY_FIELDS.method),
      compressedSize,
      localOffset: localOffset + prefix,
    },
    next: extraStart + extraLength + buffer.readUInt16LE(offset + ENTRY_FIELDS.commentLength),
  };
}

export type DirectoryBytes = {
  readonly bytes: Buffer;
  readonly count: number;
  readonly prefix: number;
  readonly base: number;
};

export function entriesOf({ bytes, count, prefix, base }: DirectoryBytes): ZipEntry[] {
  const entries: ZipEntry[] = [];
  const offsets = count > 0 ? [0] : [];
  for (const offset of offsets) {
    const { entry, next } = readEntry(bytes, { offset, prefix, base });
    entries.push(entry);
    offsets.push(...(entries.length < count ? [next] : []));
  }
  return entries;
}

export function zipDirectory(buffer: Buffer): ZipEntry[] {
  const { start, count, prefix } = directoryStart(buffer);
  const base = start + prefix;
  return entriesOf({ bytes: buffer.subarray(base), count, prefix, base });
}

export function zipEntryBytes(buffer: Buffer, entry: ZipEntry, limit?: number): Buffer {
  if (buffer.readUInt32LE(entry.localOffset) !== LOCAL_HEADER) {
    throw new Error(`broken zip local header for ${entry.name}`);
  }
  const dataStart =
    entry.localOffset +
    LOCAL_FIELDS.name +
    buffer.readUInt16LE(entry.localOffset + LOCAL_FIELDS.nameLength) +
    buffer.readUInt16LE(entry.localOffset + LOCAL_FIELDS.extraLength);
  const data = buffer.subarray(dataStart, dataStart + entry.compressedSize);
  if (entry.method === STORED) {
    return data;
  }
  if (entry.method === DEFLATED) {
    return inflateRawSync(data, limit === undefined ? {} : { maxOutputLength: limit });
  }
  throw new Error(`${entry.name} uses zip compression method ${String(entry.method)}`);
}

export function zipEntryText(buffer: Buffer, entry: ZipEntry): string {
  return zipEntryBytes(buffer, entry).toString('utf8');
}

export function bytesAt(handle: number, start: number, length: number): Buffer {
  if (!Number.isSafeInteger(start) || start < 0 || !Number.isSafeInteger(length) || length < 0) {
    throw new Error(`zip archive has no bytes at ${String(start)}`);
  }
  const buffer = Buffer.alloc(length);
  const read = readSync(handle, buffer, 0, length, start);
  if (read !== length) {
    throw new Error(`zip archive ends before byte ${String(start + length)}`);
  }
  return buffer;
}

/**
 * The central directory of an archive file, read from its last bytes without the entry data, or
 * `zip64` for an archive with a zip64 end record, or whose record may lie before the window, which
 * the caller reads whole.
 */
export function fileDirectory(handle: number, size: number): DirectoryBytes | 'zip64' {
  const tailStart = Math.max(0, size - (END_SIZE + MAX_COMMENT + MAX_TRAILING));
  const tail = bytesAt(handle, tailStart, size - tailStart);
  const end = endOfDirectory(tail);
  const locator = end - ZIP64_LOCATOR_SIZE;
  if (locator < 0 ? tailStart > 0 : tail.readUInt32LE(locator) === ZIP64_LOCATOR) {
    return 'zip64';
  }
  const { start, count, prefix } = directoryStart(tail);
  const filePrefix = prefix + tailStart;
  const base = start + filePrefix;
  if (count > 0 && (base < 0 || base > tailStart + end)) {
    throw new Error(`broken zip central directory at byte ${String(base)}`);
  }
  if (count === 0) {
    return { bytes: Buffer.alloc(0), count, prefix: filePrefix, base };
  }
  const bytes =
    base >= tailStart
      ? tail.subarray(base - tailStart, end)
      : bytesAt(handle, base, tailStart + end - base);
  return { bytes, count, prefix: filePrefix, base };
}
