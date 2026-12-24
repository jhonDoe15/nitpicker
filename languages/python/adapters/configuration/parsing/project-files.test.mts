import { mkdirSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { createScratch } from '../../test-support/scratch.mts';
import { parseToml, readProjectFile, tomlTable } from '../project-files.mts';

const scratch = createScratch();

afterEach(scratch.cleanup);

const project = (files: Readonly<Record<string, string>>) =>
  scratch.write(scratch.directory(), files);

describe('reading a file of the project', () => {
  it('never leaves the project root', () => {
    const outer = project({ 'secret.toml': 'a = 1\n', 'app/own.toml': 'b = 2\n' });
    const root = path.join(outer, 'app');

    expect(readProjectFile(root, '../secret.toml')).toBeUndefined();
    expect(tomlTable(root, '../secret.toml')).toBeUndefined();
    expect(tomlTable(root, 'own.toml')).toEqual({ b: 2 });
  });

  it('names a file it cannot read by the error code', () => {
    const root = project({});
    mkdirSync(path.join(root, 'pytest.ini'));

    expect(() => readProjectFile(root, 'pytest.ini')).toThrow(
      new Error('pytest.ini could not be read (EISDIR): fix or remove it'),
    );
  });

  it('tells a TOML table from a file that does not parse', () => {
    expect(parseToml('[tool]\nx = 1\n')).toEqual({ kind: 'table', table: { tool: { x: 1 } } });
    expect(parseToml('[tool\n').kind).toBe('invalid');
  });
});
