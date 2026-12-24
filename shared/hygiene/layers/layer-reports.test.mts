import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../test-support/temp-projects.mts';
import { layerReportsDigest, readLayers } from './layer-reports.mts';

const project = useTempProjects('nitpicker-layers-');
const REPORT = 'SF:a.ts\nDA:1,1\nend_of_record\n';

function covered(root: string, layers: string, files: readonly string[]): string[] {
  const read = readLayers(layers, { projectRoot: root, liveRoot: root }, files);
  return [...(read.get('unit')?.keys() ?? [])];
}

describe('the paths of layer reports kept outside the project', () => {
  it('are read against the project only when it is a repository of its own', () => {
    const layers = project({ 'unit/lcov.info': REPORT });
    const plain = project({ 'a.ts': '' });
    const repository = project({ 'a.ts': '' });
    mkdirSync(path.join(repository, '.git'));

    expect([plain, repository].map((root) => covered(root, layers, ['a.ts']))).toEqual([
      [],
      ['a.ts'],
    ]);
  });

  it('match nothing when two files end the same way or none has the name', () => {
    const layers = project({ 'unit/lcov.info': REPORT });
    const root = project({ 'a.ts': '' });
    mkdirSync(path.join(root, '.git'));

    expect(covered(root, layers, ['one/a.ts', 'two/a.ts'])).toEqual([]);
    expect(covered(root, layers, ['b.ts'])).toEqual([]);
  });
});

describe('the digest of the layer reports', () => {
  it('changes with a report and ignores other files', () => {
    const layers = project({ 'unit/lcov.info': REPORT });
    const before = layerReportsDigest(layers);

    writeFileSync(path.join(layers, 'unit/notes.txt'), 'x');
    const withNotes = layerReportsDigest(layers);
    writeFileSync(path.join(layers, 'unit/lcov.info'), `${REPORT}SF:b.ts\n`);

    expect(withNotes).toBe(before);
    expect(layerReportsDigest(layers)).not.toBe(before);
  });
});
