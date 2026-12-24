import { readFileSync } from 'node:fs';
import path from 'node:path';
import { expect, it } from 'vitest';
import { fixWorkingTree } from '../../../../core/fix/run-fix.mts';
import { DEFAULT_PRESET, loadLanguages } from '../../../../core/languages/language-table.mts';
import { fixOptions, topicRepository, useGitFixtures } from '../test-support/fix-test-support.mts';

await loadLanguages([DEFAULT_PRESET]);

const { createGitRepository } = useGitFixtures();
const RULE = 'prettier-format/prettier/prettier';

async function fixed(selectedRules: readonly string[], allFiles = false) {
  const { root } = topicRepository(
    createGitRepository,
    { 'src/old.ts': 'export const  old = 1;\n' },
    { 'src/new.ts': 'export const  fresh = 1;\n' },
  );
  const { fixedFiles } = await fixWorkingTree(fixOptions(root, { selectedRules, allFiles }));
  return { fixedFiles, old: readFileSync(path.join(root, 'src/old.ts'), 'utf8') };
}

it('runs Prettier on the changed files when its rule is named, and on every file with --all', async () => {
  const [named, everything] = [await fixed([RULE]), await fixed([RULE], true)];

  expect(named).toEqual({ fixedFiles: ['src/new.ts'], old: 'export const  old = 1;\n' });
  expect(everything).toEqual({
    fixedFiles: ['src/new.ts', 'src/old.ts'],
    old: 'export const old = 1;\n',
  });
});
