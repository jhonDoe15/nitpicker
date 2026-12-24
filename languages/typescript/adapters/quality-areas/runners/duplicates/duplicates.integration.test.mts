import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../../../shared/test-support/scratch-trees.mts';
import { PACKAGE_ROOT } from '../../../../../../core/tooling/tool-resolution.mts';
import { testOptions } from '../../../test-runners/typed/test-options.mts';
import { runDuplicates } from './duplicates.mts';

const tree = scratchTrees('duplicates-runner-');

function findings(files: Readonly<Record<string, string>>): unknown[] {
  return runDuplicates(
    testOptions({
      projectRoot: tree(files),
      policyRoot: PACKAGE_ROOT,
      analyzerName: 'duplicates',
      kind: 'duplicates',
      environment: process.env,
    }),
  ).map(({ rule }) => rule);
}

describe('the duplicates of a project', () => {
  it('are not looked for without a source folder', () => {
    expect(findings({ 'package.json': '{}' })).toEqual([]);
  });

  it('are none, with no renamed copy either, where a source folder holds no code', () => {
    expect(findings({ 'src/notes.md': 'text\n' })).toEqual([]);
  });
});
