import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../test-support/temp-projects.mts';
import { fieldOf } from '../readers.mts';
import { readJson } from './json-read.mts';

const project = useTempProjects('nitpicker-json-read-');

describe('readJson', () => {
  it('gives the object a file holds, and no value for other JSON', () => {
    const root = project({ 'a.json': '{"a":1}', 'b.json': '1' });

    expect(readJson(path.join(root, 'a.json'))).toEqual({ value: { a: 1 } });
    expect(readJson(path.join(root, 'b.json'))).toEqual({});
  });

  it('gives the error of a file it cannot read', () => {
    const { error } = readJson(path.join(project({}), 'missing.json'));

    expect(fieldOf(error, 'code')).toBe('ENOENT');
  });
});
