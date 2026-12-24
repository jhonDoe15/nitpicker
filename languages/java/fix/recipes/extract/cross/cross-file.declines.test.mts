import { describe, expect, it } from 'vitest';
import type { RecipeSource } from '../../../../../../core/fix/typed/fix-types.mts';
import { javaExtractRecipe } from '../test-support/in-process/java-recipe.mts';
import { type AdapterOverrides, filesOf } from '../test-support/cross-sources.mts';

const recipe = await javaExtractRecipe();

function reasons(files: readonly RecipeSource[]) {
  const { fixes, notes = [] } = recipe.plan({ files, projectRoot: '/nonexistent' });
  return [fixes.length, notes.map((note) => note.split('near-duplicate: ').at(-1))];
}

function both(overrides: AdapterOverrides) {
  return filesOf(overrides, overrides);
}

const MISMATCH = 'the differing values do not match the ones the rule found';
const FINAL = 'a field the copies read is not final';
const LOCK = 'a copy uses this or super other than as the lock of a synchronized block';

describe('javaExtractNearDuplicateRecipe declines copies in two files', () => {
  it.each([
    ['a non-final field', both({ field: 'private DateFormat format' }), FINAL],
    ['this used outside a lock', both({ call: 'this.format.setTimeZone(zone);' }), LOCK],
    [
      'fields of different types',
      filesOf({}, { field: 'private final SimpleDateFormat format' }),
      'the fields the copies read have different types',
    ],
    [
      'class names that share no word',
      filesOf({ name: 'Alpha' }, { name: 'Beta' }),
      'the class names of the copies share no word to name a shared class after',
    ],
    [
      'a second Date from another package',
      filesOf({ extra: '    java.time.Date other;\n' }, {}),
      'the file uses Date from a package that clashes with the removed import',
    ],
    ['two packages', filesOf({ package: 'other' }, {}), 'the copies are in different packages'],
  ])('leaves the source alone for %s', (_name, files, reason) => {
    expect(reasons(files)).toEqual([0, [reason]]);
  });

  it.each([
    [
      'a static method of the class',
      { call: 'reset(zone);', extra: '    private static void reset(TimeZone zone) {}\n' },
      MISMATCH,
    ],
    [
      'a static field of the class',
      {
        call: 'format.setTimeZone(ZONE);',
        extra: '    private static final TimeZone ZONE = TimeZone.getDefault();\n',
      },
      MISMATCH,
    ],
    [
      'a nested type',
      {
        call: 'format.setTimeZone(zone); Holder held = null;',
        extra: '    private static final class Holder {}\n',
      },
      'a copy uses a type nested in its class, which the shared class cannot name',
    ],
  ])('leaves the source alone for %s', (_name, overrides, reason) => {
    expect(reasons(both(overrides))).toEqual([0, [reason]]);
  });

  it('leaves copies in two folders alone', () => {
    const moved = filesOf()
      .slice(0, 2)
      .map((file) =>
        file.path.endsWith('SqlTimeAdapter.java')
          ? { ...file, path: 'src/main/java/demo/sub/SqlTimeAdapter.java' }
          : file,
      );
    expect(reasons(moved)).toEqual([0, ['the copies are in different folders']]);
  });
});
