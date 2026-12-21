import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { centralDirectory, readBinaryZip, readZip, type Zip } from './zip-entries.mts';
import { zipOf } from '../test-support/archives/zip-writer.mts';

const roots: string[] = [];
const LAUNCHER = Buffer.from('#!/bin/sh\nexec java -jar "$0"\n');
const DIRECTORY_SIGNATURE = Buffer.from([0x50, 0x4b, 0x01, 0x02]);
const ZIP64_END_SIGNATURE = Buffer.from([0x50, 0x4b, 0x06, 0x06]);
const LOCAL_OFFSET_FIELD = 42;
const END_RECORD_SIZE = 22;
const END_SIZE_FIELD = 12;
const HUGE = 0x7fffffff;
const MAX_COMMENT = 0xffff;
const MAX_TRAILING = 0x10000;
const SIZED_FILES = {
  'a.txt': 'hi',
  'b.txt': 'stored text that is long enough to differ',
  'c.txt': 'z'.repeat(500),
  'd.txt': 'ok',
};
const LAYOUTS: readonly (readonly [string, Parameters<typeof zipOf>[1]])[] = [
  ['sizes and offsets in the header', {}],
  ['offsets in the zip64 extra', { zip64: true }],
  ['sizes in the zip64 extra', { wideSizes: true }],
  ['sizes and offsets in the zip64 extra', { zip64: true, wideSizes: true }],
];
const FILES = {
  'META-INF/MANIFEST.MF': 'Manifest-Version: 1.0\nAutomatic-Module-Name: demo.lib\n',
  'demo/lib/Util.class': 'class bytes',
  'demo/lib/deep/Other.class': 'more bytes',
};

function written(buffer: Buffer): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-zip-'));
  roots.push(root);
  const file = path.join(root, 'lib.jar');
  writeFileSync(file, buffer);
  return file;
}

function directoryOffset(buffer: Buffer, position: number): number {
  return Array.from({ length: position + 1 }).reduce(
    (offset: number) => buffer.indexOf(DIRECTORY_SIGNATURE, offset + 1),
    -1,
  );
}

function texts(jar: Zip): Record<string, string | undefined> {
  return Object.fromEntries([...jar.names].map((name) => [name, jar.text(name)]));
}

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe('readZip', () => {
  it.each([
    ['a plain archive', {}],
    ['a zip64 archive', { zip64: true } as const],
  ])('lists the entries of %s and reads stored and deflated text', (_, layout) => {
    const jar = readZip(written(zipOf(FILES, layout)));

    expect([...jar.names]).toEqual(Object.keys(FILES));
    expect(jar.text('META-INF/MANIFEST.MF')).toBe(FILES['META-INF/MANIFEST.MF']);
    expect(jar.text('demo/lib/Util.class')).toBe('class bytes');
    expect(jar.text('missing')).toBeUndefined();
  });

  it('reads an archive behind a launcher script', () => {
    const jar = readZip(
      written(Buffer.concat([Buffer.from('#!/bin/sh\nexec java -jar "$0"\n'), zipOf(FILES)])),
    );

    expect([...jar.names]).toEqual(Object.keys(FILES));
    expect(jar.text('demo/lib/Util.class')).toBe('class bytes');
  });

  it('finds the real end record when the archive comment holds its signature', () => {
    const jar = readZip(written(zipOf(FILES, { comment: 'built by PK\u0005\u0006 tools' })));

    expect([...jar.names]).toEqual(Object.keys(FILES));
  });

  it.each(LAYOUTS)('reads every entry with %s', (_, options) => {
    expect(texts(readZip(written(zipOf(SIZED_FILES, options))))).toEqual(SIZED_FILES);
  });

  it.each(LAYOUTS)('reads every entry behind a launcher script with %s', (_, options) => {
    const jar = readZip(written(Buffer.concat([LAUNCHER, zipOf(SIZED_FILES, options)])));

    expect(texts(jar)).toEqual(SIZED_FILES);
  });

  it('finds an end record whose comment fills the whole 64 KiB window', () => {
    const jar = readZip(written(zipOf(FILES, { comment: 'x'.repeat(MAX_COMMENT) })));

    expect(texts(jar)).toEqual(FILES);
  });

  it('rejects a file that is not a zip archive', () => {
    expect(() => readZip(written(Buffer.from('plain text')))).toThrow(
      new Error('not a zip archive: no end of central directory record'),
    );
  });

  it('rejects a long file without an end record', () => {
    expect(() => readZip(written(Buffer.alloc(200, 'x')))).toThrow(
      new Error('not a zip archive: no end of central directory record'),
    );
  });

  it('prefers the exact end record over a fitting fake one inside the comment', () => {
    const comment = `PK\u0005\u0006${'\0'.repeat(18)} and then some more text`;
    const jar = readZip(written(zipOf(FILES, { comment })));

    expect(texts(jar)).toEqual(FILES);
  });

  it.each([
    ['a little zero padding', 16],
    ['zero padding filling the whole window', MAX_COMMENT + MAX_TRAILING],
  ])('reads an archive followed by %s', (_, padding) => {
    const jar = readZip(written(Buffer.concat([zipOf(FILES), Buffer.alloc(padding)])));

    expect(texts(jar)).toEqual(FILES);
  });

  it('rejects an end record further from the end than the comment and padding window', () => {
    const buffer = Buffer.concat([zipOf(FILES), Buffer.alloc(MAX_COMMENT + MAX_TRAILING + 1)]);

    expect(() => readZip(written(buffer))).toThrow(
      new Error('not a zip archive: no end of central directory record'),
    );
  });

  it('rejects a broken central directory signature and names its byte', () => {
    const buffer = zipOf(FILES);
    const broken = directoryOffset(buffer, 1);
    buffer.writeUInt32LE(0, broken);

    expect(() => readZip(written(buffer))).toThrow(
      new Error(`broken zip central directory at byte ${String(broken)}`),
    );
  });

  it('rejects a broken local header only when that entry is read', () => {
    const buffer = zipOf(FILES);
    buffer.writeUInt32LE(0, 0);
    const jar = readZip(written(buffer));

    expect(() => jar.text('META-INF/MANIFEST.MF')).toThrow(
      new Error('broken zip local header for META-INF/MANIFEST.MF'),
    );
    expect(jar.text('demo/lib/Util.class')).toBe('class bytes');
  });

  it('rejects an unknown compression method only when that entry is read', () => {
    const buffer = zipOf(FILES);
    buffer.writeUInt16LE(9, directoryOffset(buffer, 1) + 10);
    const jar = readZip(written(buffer));

    expect(() => jar.text('demo/lib/Util.class')).toThrow(
      new Error('demo/lib/Util.class uses zip compression method 9'),
    );
    expect(jar.text('META-INF/MANIFEST.MF')).toBe(FILES['META-INF/MANIFEST.MF']);
  });

  it('lists nothing for an archive without entries', () => {
    expect([...readZip(written(zipOf({}))).names]).toEqual([]);
  });

  it('rejects a zip64 archive whose zip64 end record is gone', () => {
    const buffer = zipOf(FILES, { zip64: true });
    buffer.writeUInt32LE(0, buffer.indexOf(ZIP64_END_SIGNATURE));

    expect(() => readZip(written(buffer))).toThrow(
      new Error('zip64 archive without a zip64 end of central directory record'),
    );
  });

  it('rejects the entry whose local offset the archive leaves out, when that entry is read', () => {
    const buffer = zipOf(FILES);
    buffer.writeUInt32LE(0xffffffff, directoryOffset(buffer, 0) + LOCAL_OFFSET_FIELD);
    const jar = readZip(written(buffer));

    expect(() => jar.text('META-INF/MANIFEST.MF')).toThrow(
      new Error('zip archive has no bytes at NaN'),
    );
    expect(jar.text('demo/lib/Util.class')).toBe('class bytes');
  });

  it('reads a central directory that starts before the end window', () => {
    const entries = Object.fromEntries(
      Array.from({ length: 3000 }, (_, index) => [`demo/deep/Class${String(index)}.class`, 'x']),
    );
    const big = 'b'.repeat(MAX_COMMENT + MAX_TRAILING);
    const jar = readZip(written(zipOf({ 'big.bin': big, ...entries, 'last.txt': 'end' })));

    expect(jar.names.size).toBe(3002);
    expect(jar.text('last.txt')).toBe('end');
    expect(jar.text('big.bin')).toBe(big);
  });
});

describe('centralDirectory', () => {
  it('changes with an entry whose content changes but whose size does not', () => {
    const before = centralDirectory(written(zipOf({ 'dep/A.class': 'x' })));
    const after = centralDirectory(written(zipOf({ 'dep/A.class': 'y' })));

    expect([before.kind, after.kind]).toEqual(['directory', 'directory']);
    expect(
      before.kind === 'directory' && after.kind === 'directory' && before.bytes.equals(after.bytes),
    ).toBe(false);
  });

  it('says a zip64 archive is zip64, for the caller to read whole', () => {
    expect(centralDirectory(written(zipOf(FILES, { zip64: true }))).kind).toBe('zip64');
  });

  it('says an archive whose directory is larger than the file is unreadable', () => {
    const buffer = zipOf(FILES);
    buffer.writeUInt32LE(HUGE, buffer.length - END_RECORD_SIZE + END_SIZE_FIELD);
    const found = centralDirectory(written(buffer));

    expect(found.kind === 'unreadable' && String(found.error)).toBe(
      `Error: broken zip central directory at byte ${String(buffer.length - END_RECORD_SIZE - HUGE)}`,
    );
  });

  it('says a file that is not an archive is unreadable', () => {
    expect(centralDirectory(written(Buffer.from('plain text'))).kind).toBe('unreadable');
  });
});

describe('readBinaryZip', () => {
  const BINARY = Buffer.from([0xca, 0xfe, 0xba, 0xbe, 0x80, 0xff, 0x00, 0xc3]);

  it.each([{ options: {} }, { options: { zip64: true as const } }])(
    'returns the bytes of an entry unchanged, whether the archive stores or compresses it (%j)',
    ({ options }) => {
      const zip = readBinaryZip(written(zipOf({ 'a.class': BINARY, 'b.txt': 'hi' }, options)));
      expect([...zip.names]).toEqual(['a.class', 'b.txt']);
      expect(zip.bytes('a.class')).toEqual(BINARY);
      expect(zip.bytes('b.txt')?.toString()).toBe('hi');
      expect(zip.bytes('missing')).toBeUndefined();
    },
  );
});
