import path from 'node:path';
import { runInNewContext } from 'node:vm';
import { describe, expect, it } from 'vitest';
import {
  encodedValue,
  hasEncodedRegExp,
  isDependencyCruiserOwnedOption,
  patternSource,
  revivedExpression,
  withDependencyCruiserFiles,
  withoutKnipCompilers,
} from '../config-values.mts';

const ONLY_DATA = 'only JSON values and regular expressions can be used';
const REGEXP_KEY = '$nitpickerRegExp';

class Widget {
  readonly id = 1;
}
const anonymous: object = new (class {
  readonly id = 1;
})();
const numberedName: object = new (class {
  static name = 5;
  readonly id = 1;
})();
const circular: Record<string, unknown> = { list: [] };
circular['self'] = circular;
const withBadConstructor = { __proto__: { constructor: 1 } };

describe('encodedValue', () => {
  it('encodes data and keeps regular expressions as tagged sources', () => {
    const value = { a: [1, 'b', true, undefined], p: /x+/gu, nested: { q: /y/u } };
    expect(encodedValue(value)).toEqual({
      a: [1, 'b', true, null],
      p: { [REGEXP_KEY]: ['x+', 'gu'] },
      nested: { q: { [REGEXP_KEY]: ['y', 'u'] } },
    });
    expect(encodedValue(Object.create(null))).toEqual({});
  });

  it.each([
    ['a function', () => 1, 'a function'],
    ['a symbol', Symbol('s'), 'a symbol'],
    ['a class instance', new Widget(), 'a Widget'],
    ['an instance of an unnamed class', anonymous, 'an object with a prototype'],
    ['an instance whose class name is not text', numberedName, 'an object with a prototype'],
    [
      'an object whose constructor is not callable',
      withBadConstructor,
      'an object with a prototype',
    ],
    ['a date', new Date(0), 'a Date'],
  ])('rejects %s at the top level', (_name, value, what) => {
    expect(() => encodedValue(value)).toThrow(
      new TypeError(`the exported value is ${what}; ${ONLY_DATA}`),
    );
  });

  it('names the path of a nested value and the place it came from', () => {
    expect(() => encodedValue({ a: [1, { b: () => 1 }] }, 'knip.json')).toThrow(
      new TypeError(`knip.json: a[1].b is a function; ${ONLY_DATA}`),
    );
  });

  it('rejects a circular reference', () => {
    expect(() => encodedValue(circular, 'cfg')).toThrow(
      new TypeError(`cfg: self is a circular reference; ${ONLY_DATA}`),
    );
  });
});

describe('regular expression helpers', () => {
  it('reads the source of a pattern, an encoded pattern or anything else', () => {
    expect(patternSource(/a.b/u)).toBe('a.b');
    expect(patternSource({ [REGEXP_KEY]: ['c', 'u'] })).toBe('c');
    expect(patternSource({ [REGEXP_KEY]: 'c' })).toEqual({ [REGEXP_KEY]: 'c' });
    expect(patternSource('plain')).toBe('plain');
  });

  it('spots encoded patterns and revives them in an expression', () => {
    const encoded = encodedValue({ p: /a/g });
    expect(hasEncodedRegExp(encoded)).toBe(true);
    expect(hasEncodedRegExp({ p: 'a' })).toBe(false);
    const revived: unknown = runInNewContext(revivedExpression(encoded));
    expect(revived).toEqual({ p: /a/g });
    expect(revivedExpression(1)).toBe(
      `JSON.parse("1", (_key, item) => Array.isArray(item?.["${REGEXP_KEY}"]) ? ` +
        `new RegExp(...item["${REGEXP_KEY}"]) : item)`,
    );
  });
});

describe('dependency-cruiser options', () => {
  it('knows the options nitpicker owns', () => {
    expect(isDependencyCruiserOwnedOption('outputTo')).toBe(true);
    expect(isDependencyCruiserOwnedOption('doNotFollow')).toBe(false);
  });

  it('resolves webpack and babel file names against the root and leaves other options', () => {
    const config = {
      extends: 'x',
      options: {
        webpackConfig: { fileName: 'conf/webpack.js', env: 1 },
        babelConfig: { fileName: 7 },
        doNotFollow: { fileName: 'kept.js' },
        flag: true,
      },
    };
    expect(withDependencyCruiserFiles(config, '/work/app')).toEqual({
      extends: 'x',
      options: {
        webpackConfig: { fileName: path.resolve('/work/app', 'conf/webpack.js'), env: 1 },
        babelConfig: { fileName: 7 },
        doNotFollow: { fileName: 'kept.js' },
        flag: true,
      },
    });
  });

  it.each([['text'], [{ extends: 'x' }], [{ options: 'x' }]])(
    'returns the config %j as it is when it has no options object',
    (config) => {
      expect(withDependencyCruiserFiles(config, '/work/app')).toBe(config);
    },
  );
});

describe('withoutKnipCompilers', () => {
  it('drops the compilers at the root and in each workspace', () => {
    const config = {
      entry: ['a'],
      compilers: {},
      syncCompilers: {},
      asyncCompilers: {},
      workspaces: { '.': { compilers: {}, entry: ['b'] }, 'packages/x': 'raw', 'packages/y': null },
    };
    expect(withoutKnipCompilers(config)).toEqual({
      entry: ['a'],
      workspaces: { '.': { entry: ['b'] }, 'packages/x': 'raw', 'packages/y': null },
    });
  });

  it('returns a config without workspaces, or one that is not an object, minus the compilers', () => {
    expect(withoutKnipCompilers({ compilers: {}, entry: ['a'] })).toEqual({ entry: ['a'] });
    expect(withoutKnipCompilers('text')).toBe('text');
  });
});
