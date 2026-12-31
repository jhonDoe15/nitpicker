import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { jvmTrees } from './tree-request.mts';

const projectWith = useTempProjects('nitpicker-tree-request-');
const JAVA = 'class A {\n  int twice(int x) {\n    return x * 2;\n  }\n}\n';
const KOTLIN = 'fun thrice(x: Int): Int {\n    return x * 3\n}\n';
const NEGATED = 'class A {\n  boolean f(int n) {\n    return n > 3 && n > 5;\n  }\n}\n';
const NOTHING = { fixes: [], notes: [] };

async function fixedFiles(mode: string): Promise<unknown[]> {
  const result = await jvmTrees({
    root: '.',
    files: ['A.java'],
    texts: { 'A.java': NEGATED },
    mode,
  });
  return listOf(fieldOf(result, 'fixes')).map((fix) => fieldOf(fieldOf(fix, 'finding'), 'path'));
}

describe('jvmTrees', () => {
  it('reads the units of Java and Kotlin files under the root', async () => {
    const root = projectWith({ 'A.java': JAVA, 'b.kt': KOTLIN });
    const units = listOf(await jvmTrees({ root, files: ['A.java', 'b.kt'] }));

    expect(units.map((unit) => fieldOf(unit, 'file'))).toEqual(['A.java', 'b.kt']);
  });

  it('refuses a file outside the root', async () => {
    const root = projectWith({});

    await expect(jvmTrees({ root, files: ['../A.java'] })).rejects.toThrow(
      `../A.java is outside ${root}`,
    );
  });

  it('plans fixes for the given texts in the fixer modes', async () => {
    expect([await fixedFiles('shorter'), await fixedFiles('switches')]).toEqual([['A.java'], []]);
  });

  it('reads a file without a text as empty', async () => {
    const request = { root: '.', files: ['A.java'], texts: {}, mode: 'shorter' };

    expect(await jvmTrees(request)).toEqual({ fixes: [], notes: [] });
  });

  it('extracts from the given texts in any other mode, ignoring a text that is no string', async () => {
    const texts = { 'A.java': JAVA, 'b.kt': KOTLIN, 'C.java': 1 };
    const files = ['A.java', 'b.kt', 'C.java'];

    expect([
      await jvmTrees({ root: '.', files, texts, mode: 'partial' }),
      await jvmTrees({ root: '.', files, texts, mode: 'unknown' }),
      await jvmTrees({ root: '.', files: [], texts }),
    ]).toEqual([NOTHING, NOTHING, NOTHING]);
  });
});
