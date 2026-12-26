import { closeSync, openSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../test-support/temp-projects.mts';
import { bytesAt } from './zip-format.mts';

const projectWith = useTempProjects('nitpicker-zip-format-');

describe('reading bytes of an archive file', () => {
  it.each([
    [-1, 4],
    [Number.NaN, 4],
    [0, -1],
    [0, Number.POSITIVE_INFINITY],
  ])('refuses the range from %s of length %s', (start, length) => {
    expect(() => bytesAt(0, start, length)).toThrow(`zip archive has no bytes at ${String(start)}`);
  });

  it('refuses a range that reaches past the end of the file', () => {
    const folder = projectWith({ 'a.zip': 'four' });
    const handle = openSync(`${folder}/a.zip`, 'r');

    expect(() => bytesAt(handle, 2, 10)).toThrow('zip archive ends before byte 12');
    closeSync(handle);
  });
});
