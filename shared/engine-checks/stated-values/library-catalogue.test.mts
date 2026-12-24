import { runInThisContext } from 'node:vm';
import * as toolkit from 'es-toolkit';
import lodash from 'lodash';
import { describe, expect, it } from 'vitest';
import catalogue from '../../../engine/src/stated/provided/catalogue.json' with { type: 'json' };

interface Library {
  readonly module: string;
  readonly function: string;
}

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

function inputs(parameters: readonly string[]): unknown[][] {
  if (parameters.includes('size')) {
    return LISTS.flatMap((list) => SIZES.map((size) => [list, size]));
  }
  return TEXTS.map((text) => [text]);
}

function answers(provider: unknown, given: readonly unknown[][]): unknown[] {
  if (typeof provider !== 'function') {
    throw new TypeError('The catalogue names something that is not a function');
  }
  return given.map((values): unknown => Reflect.apply(provider, undefined, values));
}

function provided(library: Library): unknown {
  const single = Object.entries(lodash).find(
    ([name]) => `lodash.${name.toLowerCase()}` === library.module,
  );
  const source: object = library.module === 'es-toolkit' ? toolkit : lodash;
  return single?.[1] ?? Reflect.get(source, library.function);
}

const PAIRS = catalogue.script.flatMap(({ parameters, bodies, libraries }) =>
  bodies.flatMap((body) =>
    libraries.map((library) => ({ parameters, body, library, module: library.module })),
  ),
);

describe('the catalogue of library functions', () => {
  it.each(PAIRS)('$body answers as $module does', ({ parameters, body, library }) => {
    const given = inputs(parameters);
    expect(answers(runInThisContext(body), given)).toEqual(answers(provided(library), given));
  });
});
