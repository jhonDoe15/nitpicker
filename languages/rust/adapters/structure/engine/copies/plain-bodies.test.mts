import { describe, expect, it } from 'vitest';
import { copiedPairs, engine } from './test-support/copy-report.mts';

const ROOT = 'pub mod one;\npub mod two;\n';
const FIELDS = ['id', 'name', 'address', 'phone', 'city', 'country', 'comment', 'reference'];

function built(value: (field: string) => string, last = ''): string {
  return `Shop {
${FIELDS.map((field) => `        ${field}: ${value(field)},`).join('\n')}${last}
    }`;
}

function copiesOf(body: string, parameters = 'row: ShopRow'): string[] {
  const one = `pub fn read(${parameters}) -> Shop {\n    ${body}\n}\n`;
  return copiedPairs({
    'src/lib.rs': ROOT,
    'src/one.rs': one,
    'src/two.rs': one.replace('fn read', 'fn load'),
  });
}

const PARAMETERS = 'store: Store, source: PathBuf, target: PathBuf, first: Range, second: Range';
const GIVEN = 'source, target, first.start, first.end, second.start, second.end';
const REPORTED = ['src/two.rs load = src/one.rs:1 read'];

describe.skipIf(engine === undefined)('exact copies whose body only hands values on', () => {
  it.each([
    ['copies each field', built((field) => `row.${field}`)],
    ['converts each field', built((field) => `row.${field}.into()`)],
    ['converts with a named function', built((field) => `row.${field}.map(Text::from)`)],
    ['wraps each field', built((field) => `Text::from(&row.${field})`)],
    ['wraps the result', `Ok(${built((field) => `row.${field}.parse()?`)})`],
    [
      'fills the rest with defaults',
      built((field) => `row.${field}`, '\n        ..Default::default()'),
    ],
    [
      'builds a value inside',
      built((field) =>
        field === 'city' ? 'City { name: row.city, code: row.code }' : `row.${field}`,
      ),
    ],
  ])('leaves out a conversion that %s', (_, body) => {
    expect(copiesOf(body)).toEqual([]);
  });

  it.each([
    ['a method', `store.copy_range(${GIVEN})`],
    ['a function', `storage::copy_range(${GIVEN}, Mode::Fast, Limits::default())`],
    ['a method and passes its error on', `Ok(store.copy_range(${GIVEN}).await?)`],
  ])('leaves out a call of %s', (_, body) => {
    expect(copiesOf(body, PARAMETERS)).toEqual([]);
  });
});

describe.skipIf(engine === undefined)('exact copies whose body does work of its own', () => {
  it.each([
    ['reads from two values', built((field) => (field === 'city' ? 'other.city' : `row.${field}`))],
    ['works out a field', built((field) => (field === 'phone' ? 'row.phone + 1' : `row.${field}`))],
    ['negates a field', built((field) => (field === 'phone' ? '!row.phone' : `row.${field}`))],
    ['looks a field up', built((field) => (field === 'city' ? 'row.get(row.id)' : `row.${field}`))],
    [
      'calls a function for a field',
      built((field) => (field === 'city' ? 'city_of(row.city)' : `row.${field}`)),
    ],
  ])('reports a function that %s', (_, body) => {
    expect(copiesOf(body, 'row: ShopRow, other: ShopRow')).toEqual(REPORTED);
  });

  it.each([
    ['an argument it works out', `store.copy_range(${GIVEN}, first.end - first.start, None)`],
    ['a receiver it opens first', `store.open(source, target).copy_range(${GIVEN}, first, second)`],
  ])('reports a call with %s', (_, body) => {
    expect(copiesOf(body, PARAMETERS)).toEqual(REPORTED);
  });
});
