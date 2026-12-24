import { describe, expect, it } from 'vitest';
import type { RecipeSource } from '../../../../../../core/fix/typed/fix-types.mts';
import { fieldOf, listOf } from '../../../../../../shared/values/readers.mts';
import { javaRecipes } from '../test-support/in-process/java-recipe.mts';
import {
  type AdapterOverrides,
  BASE,
  appliedFiles,
  filesOf,
} from '../test-support/cross-sources.mts';
import { compileFilesStatus, javacAvailable } from '../test-support/javac.mts';

const { javaExtractInProcess: recipe } = await javaRecipes();

const FOLDER = 'src/main/java/demo';
const COVER = 'the code uses a value of the differing type in a way a type parameter cannot cover';

function plan(files: readonly RecipeSource[]) {
  const { fixes, notes = [] } = recipe.plan({ files, projectRoot: '/nonexistent' });
  return { fixes, notes, after: appliedFiles(files, fixes) };
}

function both(overrides: AdapterOverrides) {
  return filesOf({ write: true, ...overrides }, { write: true, ...overrides });
}

describe('javaExtractNearDuplicateRecipe with a differing type that has a common supertype', () => {
  it('passes the value as java.util.Date when it is only checked and formatted', () => {
    const { fixes, after } = plan(both({}));
    expect([fixes.length, listOf(fieldOf(fixes[0], 'alsoFixes')).length]).toEqual([1, 1]);
    expect(after[`${FOLDER}/SqlAdapters.java`]).toMatchInlineSnapshot(`
      "package demo;

      import java.text.DateFormat;
      import java.text.ParseException;
      import java.util.Date;
      import java.util.TimeZone;

      @SuppressWarnings("JavaUtilDate")
      final class SqlAdapters {
          private SqlAdapters() {}

          static <T, E extends Exception> T sharedRead(
                  String in,
                  Object lock,
                  DateFormat format,
                  String valueValue,
                  LongCreator<T, E> creator) throws E {
              if (in.isEmpty()) {
                  return null;
              }
              String s = in.trim();
              synchronized (lock) {
                  TimeZone zone = format.getTimeZone(); // Save the original time zone
                  try {
                      Date parsed = format.parse(s);
                      return creator.create(parsed.getTime());
                  } catch (ParseException e) {
                      throw new IllegalArgumentException("Failed parsing '" + s + valueValue + in.length(), e);
                  } finally {
                      format.setTimeZone(zone); // Restore the original time zone after parsing
                  }
              }
          }

          static void sharedWrite(StringBuilder out, Date value, Object lock, DateFormat formatValue) {
              if (value == null) {
                  out.append("null");
                  return;
              }
              String text;
              synchronized (lock) {
                  text = formatValue.format(value);
              }
              out.append(text);
          }

          interface LongCreator<T, E extends Exception> {
              T create(long argument0) throws E;
          }
      }
      "
    `);
    expect(after[`${FOLDER}/SqlDateAdapter.java`]).toMatchInlineSnapshot(`
      "package demo;

      import java.sql.Date;
      import java.text.DateFormat;
      import java.text.SimpleDateFormat;

      @SuppressWarnings("JavaUtilDate")
      final class SqlDateAdapter extends Adapter<Date> {
          private final DateFormat format = new SimpleDateFormat("MMM d, yyyy");

          @Override
          public Date read(String in) {
              return SqlAdapters.sharedRead(in, this, format, "' as SQL Date; at ", Date::new);
          }

          public void write(StringBuilder out, Date value) {
              SqlAdapters.sharedWrite(out, value, this, format);
          }
      }
      "
    `);
  });

  it.runIf(javacAvailable())('produces code that compiles', () => {
    const result = compileFilesStatus({ 'Adapter.java': BASE, ...plan(both({})).after });
    expect([result.status, result.stderr]).toEqual([0, '']);
  });

  it.each([
    ['a method call on the value', both({ use: 'format.format(value) + value.getTime()' }), COVER],
    [
      'a formatter that is not a DateFormat',
      both({ field: 'private final java.text.Format format' }),
      undefined,
    ],
  ])('keeps the write copies for %s', (_name, files, reason) => {
    const { fixes, notes = [] } = recipe.plan({ files, projectRoot: '/nonexistent' });
    const found = notes.map((note) => note.split('near-duplicate: ').at(-1));
    expect([
      fixes.length,
      found.length > 0,
      reason === undefined || found.includes(reason),
    ]).toEqual([1, true, true]);
  });
});

const FUNCTION = 'java.util.function.Function<java.text.DateFormat, String>';
const SUPPLIER = 'java.util.function.Supplier<String>';

function reasons(use: string, second = use) {
  const files = filesOf({ write: true, use }, { write: true, use: second });
  const { fixes, notes = [] } = recipe.plan({ files, projectRoot: '/nonexistent' });
  return [fixes.length, notes.map((note) => note.split('near-duplicate: ').at(-1))];
}

function inLambda(statement: string, type = 'java.sql.Date') {
  const text = `{ ${statement.replace('TYPE', type)} return format.format(value); }`;
  return `((${SUPPLIER}) () -> ${text}).get()`;
}

describe('javaExtractNearDuplicateRecipe bounds a differing date type', () => {
  it('bounds a value that is only formatted', () => {
    expect(reasons('format.format(value)')).toEqual([1, []]);
  });

  it.each([
    ['a lambda parameter', `((${FUNCTION}) format -> format.format(value)).apply(format)`],
    [
      'a pattern',
      'new Object() instanceof java.text.DateFormat format ? format.format(value) : ""',
    ],
  ])('keeps the copies when %s hides the formatter field', (_name, use) => {
    expect(reasons(use)).toEqual([1, [COVER]]);
  });

  it('keeps the copies when a call has another name than format', () => {
    expect(reasons('format.equals(value) ? "same" : "other"')).toEqual([1, [COVER]]);
  });

  it('keeps the copies when format takes more than the value', () => {
    const use =
      'format.format(value, new StringBuffer(), new java.text.FieldPosition(0)).toString()';
    expect(reasons(use)).toEqual([1, [COVER]]);
  });

  it('keeps the copies when the method declares a var', () => {
    expect(reasons(inLambda('var unused = 1;'))).toEqual([1, [COVER]]);
    expect(reasons(inLambda('String unused = "";'))).toEqual([1, []]);
  });

  it('keeps the copies when a local has the differing type', () => {
    const first = inLambda('TYPE copy = null;', 'java.sql.Date');
    const second = inLambda('TYPE copy = null;', 'Time');
    expect(reasons(first, second)).toEqual([1, [COVER]]);
  });
});
