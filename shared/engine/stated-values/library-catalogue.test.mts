import { readFileSync } from 'node:fs';
import { runInThisContext } from 'node:vm';
import * as toolkit from 'es-toolkit';
import lodash from 'lodash';
import { describe, expect, it } from 'vitest';

interface Entry {
  does: string;
  parameters: string[];
  bodies: string[];
  libraries: { module: string; function: string }[];
}

type Callable = (...values: readonly unknown[]) => unknown;

const FILE = new URL('../../../engine/src/stated/provided/catalogue.json', import.meta.url);
const { script } = JSON.parse(readFileSync(FILE, 'utf8')) as { script: Entry[] };

const ASCII = Array.from({ length: 128 }, (_, code) => String.fromCodePoint(code));
const TEXTS = [
  '',
  ' ',
  ...ASCII,
  ASCII.join(''),
  'a.b*c',
  '^$',
  String.raw`\\$&`,
  '$1 $& $$',
  '&amp;&lt;',
  `<a href="x">'&'</a>`,
  '\u{1F600}é\uD800',
];
const LISTS = [0, 1, 2, 3, 7, 10].map((length) => Array.from({ length }, (_, at) => at));
const SIZES = [1, 2, 3, 7, 11, 100];

function inputs(entry: Entry): unknown[][] {
  if (entry.parameters.includes('size')) {
    return LISTS.flatMap((list) => SIZES.map((size) => [list, size]));
  }
  return TEXTS.map((text) => [text]);
}

function provided(library: Entry['libraries'][number]): Callable {
  const single = Object.entries(lodash).find(
    ([name]) => `lodash.${name.toLowerCase()}` === library.module,
  );
  const source: object = library.module === 'es-toolkit' ? toolkit : lodash;
  return (single?.[1] ?? Reflect.get(source, library.function)) as Callable;
}

const PAIRS = script.flatMap((entry) =>
  entry.bodies.flatMap((body) =>
    entry.libraries.map((library) => ({ entry, body, library, module: library.module })),
  ),
);

describe('the catalogue of library functions', () => {
  it.each(PAIRS)('$body answers as $module does', ({ entry, body, library }) => {
    const written = runInThisContext(body) as Callable;
    const given = inputs(entry);
    expect(given.map((values) => written(...values))).toEqual(
      given.map((values) => provided(library)(...values)),
    );
  });
});
