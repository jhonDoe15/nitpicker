import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../../../../core/diff/git/test-support/git-repository.mts';
import { writeJar } from '../test-support/metadata-jar.mts';
import { readJarEntries } from './jar-entries.mts';

const { temporaryRoot } = useGitFixtures();
const METHOD_AT = 10;
const UNKNOWN_METHOD = 99;

function jar(damage: (bytes: Buffer) => Buffer): string {
  const file = path.join(temporaryRoot('nitpicker-jar-'), 'lib.jar');
  writeJar(file, { 'a.json': '{}' });
  writeFileSync(file, damage(readFileSync(file)));
  return file;
}

describe('readJarEntries on a damaged archive', () => {
  it.each([
    ['a file that is no archive', () => Buffer.from('not a zip')],
    ['a cut-off end record', () => Buffer.from([0x50, 0x4b, 0x05, 0x06, 0])],
    ['a damaged local header', (bytes: Buffer) => bytes.fill(0, 0, 4)],
    [
      'a damaged central directory',
      (bytes: Buffer) => {
        bytes.writeUInt32LE(0, bytes.indexOf(Buffer.from([0x50, 0x4b, 0x01, 0x02])));
        return bytes;
      },
    ],
    [
      'an unsupported compression method',
      (bytes: Buffer) => {
        const central = bytes.indexOf(Buffer.from([0x50, 0x4b, 0x01, 0x02]));
        bytes.writeUInt16LE(UNKNOWN_METHOD, central + METHOD_AT);
        return bytes;
      },
    ],
  ])('reads no entry from %s', (_name, damage) => {
    expect(readJarEntries(jar(damage), ['a.json'])).toEqual([]);
  });
});
