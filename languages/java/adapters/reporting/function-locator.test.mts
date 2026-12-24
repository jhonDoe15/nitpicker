import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../shared/test-support/scratch-trees.mts';
import { functionUnitLocator, sourceTextReader } from './function-locator.mts';

const GONE = 'Gone.java';

const trees = scratchTrees('nitpicker-function-locator-');

describe('the source a function locator reads', () => {
  it('is only a file of the project', () => {
    const root = trees({ 'A.java': 'class A {}\n' });
    const read = sourceTextReader(root);

    expect(['A.java', GONE, '../A.java'].map(read)).toEqual(['class A {}\n', undefined, undefined]);
  });

  it('names a measured function of a file that is gone, without anchors', () => {
    const unit = { file: GONE, name: 'Gone.f', start: 1, end: 3 };
    const reportRoot = trees({
      'structure.json': JSON.stringify([{ ...unit, startLine: 1, endLine: 3, complexity: 1 }]),
    });
    const locate = functionUnitLocator({ projectRoot: trees({}), reportRoot, kotlin: false });

    expect(locate(GONE, 2)).toEqual({ name: 'Gone.f' });
  });
  it('does not name a method without a body', () => {
    const unit = { file: GONE, name: 'Gone.f', start: 1, end: 3, declaration: true };
    const reportRoot = trees({ 'structure.json': JSON.stringify([unit]) });
    const locate = functionUnitLocator({ projectRoot: trees({}), reportRoot, kotlin: false });

    expect(locate(GONE, 2)).toBeUndefined();
  });
});
