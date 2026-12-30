import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { tokenCopies } from '../../../../core/tooling/jscpd/token-copies/token-copies.mts';
import { fieldOf, listOf, textOf } from '../../../../shared/values/readers.mts';
import { resolveLayout, resolveLayoutFor } from '../layout.mts';
import { layoutJscpdConfig } from '../project-configs/typescript/layout-rewrites.mts';
import { defaultJscpd } from './test-support/default-jscpd.mts';

const defaultConfig = defaultJscpd();
const productionIgnore: string[] = [...layoutJscpdConfig(defaultConfig, resolveLayout()).ignore];

function copiesIn(fixture: string, settings: object = {}): string[][] {
  const project = path.join(import.meta.dirname, 'fixtures', fixture);
  const scan = { project, path: ['.'], format: ['typescript'], ...settings };
  const [report] = tokenCopies([scan], process.env) ?? [];
  return listOf(fieldOf(report, 'duplicates')).map((duplicate) =>
    ['firstFile', 'secondFile'].map((side) => textOf(fieldOf(fieldOf(duplicate, side), 'name'))),
  );
}

describe('duplicate-code report', () => {
  it('reports a copied production-sized token block', () => {
    expect(copiesIn('clones')).toEqual([['first.ts', 'second.ts']]);
  });

  it('reports a component copied between two tsx files in the shipped formats', () => {
    expect(copiesIn('tsx-clones', { format: defaultConfig.format })).toEqual([
      ['first.tsx', 'second.tsx'],
    ]);
  });

  it('reports a helper copied between two test files', () => {
    expect(copiesIn('test-clones', { ignore: productionIgnore })).toEqual([
      ['first.test.ts', 'second.test.ts'],
    ]);
  });

  it('does not invent a clone for distinct small modules', () => {
    expect(copiesIn('low-signal')).toEqual([]);
  });

  it('excludes dist, build, and generated paths', () => {
    expect(copiesIn('excluded', { ignore: productionIgnore })).toEqual([]);
  });

  it('analyses the folders the project takes off the skipped list', () => {
    const { ignore } = layoutJscpdConfig(
      defaultConfig,
      resolveLayoutFor({ duplicates: { skippedFolders: ['dist'] } }),
    );

    expect(
      copiesIn('excluded', { ignore }).map((files) =>
        files.map((file) => path.basename(file)).sort(),
      ),
    ).toEqual([['fifth.ts', 'fourth.ts']]);
  });

  it.each(['first.ts', 'second.ts'])(
    'finds no clone when an exclude takes out %s of the pair',
    (excluded) => {
      expect(copiesIn('clones', { ignore: [`**/${excluded}`] })).toEqual([]);
    },
  );

  it('fails when more lines are copied than the threshold allows', () => {
    expect(() => copiesIn('clones', { threshold: 1 })).toThrow('over threshold (1.0%)');
  });
});
