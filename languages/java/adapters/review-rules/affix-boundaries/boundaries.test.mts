import { describe, expect, it } from 'vitest';
import { parseSource } from '../max-value-sums/source/source-file.mts';
import { sourceRunners } from '../test-support/source-runners.mts';
import { textOf } from '../token-calls/calls.mts';
import { affixBoundaryRule } from './affix-boundaries.mts';
import { findAffixChecks } from './affix-calls.mts';
import { initializerOf } from './boundaries.mts';

const { java } = sourceRunners({
  find: findAffixChecks,
  pick: ({ kind }) => kind,
  java: {
    file: 'Files.java',
    wrap: (body) =>
      `class Files {\n  void check(String pathname, String base, String packageName) {\n` +
      `${body}\n  }\n}\n`,
  },
  kotlin: { file: 'Files.kt', wrap: (body) => body },
});

function checkOf(root: string) {
  return java(`String root = ${root}; if (pathname.startsWith(root)) { }`);
}

describe('a prefix held in a variable', () => {
  it('is bounded when it was built to end with a separator', () => {
    expect(checkOf('base + File.separator')).toEqual([]);
    expect(checkOf('base.concat("/")')).toEqual([]);
    expect(checkOf('String.join("/", base, "")')).toEqual([]);
    expect(checkOf('base + separator()')).toEqual([]);
  });

  it('is reported when nothing adds a separator', () => {
    expect(checkOf('normalize(base)')).toEqual(['prefix']);
    expect(checkOf('base.concat("x")')).toEqual(['prefix']);
  });

  it('is left alone when its assignments lead back to itself', () => {
    expect(java('String root = base; root = root; if (pathname.startsWith(root)) { }')).toEqual([]);
  });
});

describe('the receiver and the prefix name', () => {
  it('follows a field read through this and a package name prefix', () => {
    expect(java('if (this.pathname.startsWith(base)) { }')).toEqual(['prefix']);
    expect(java('if (pathname.startsWith(packageName)) { }')).toEqual(['prefix']);
  });
});

describe('a second call in the same condition', () => {
  it('guards the check when it tests the prefix with its separator', () => {
    expect(java('if (pathname.startsWith(base) && pathname.indexOf(base + "/") == 0) { }')).toEqual(
      [],
    );
  });

  it('does not guard it without the prefix or without the separator', () => {
    expect(java('if (pathname.startsWith(base) && pathname.contains("/")) { }')).toEqual([
      'prefix',
    ]);
    expect(java('if (pathname.startsWith(base) && pathname.contains(base)) { }')).toEqual([
      'prefix',
    ]);
  });
});

describe('the start of an initializer', () => {
  it('runs to the end of a file that does not close the statement', () => {
    const source = parseSource('String root = base + "/"', { file: 'A.java', kotlin: false });
    const range = initializerOf(source, 'root');
    expect(range === undefined ? '' : textOf(source, range)).toBe('base+"/"');
  });
});

describe('the advice for each kind of boundary', () => {
  it('names the whole-segment, host and origin forms', () => {
    const advice = (kind: string, kotlin: boolean) =>
      affixBoundaryRule.message({ line: 1, symbol: 'startsWith', key: 'k', kind }, kotlin);
    expect(advice('prefix', false)).toBe(
      'A text prefix check also accepts siblings that only share the text (`/foo` matches ' +
        '`/foobar`). Compare whole segments: `x.equals(base) || x.startsWith(base + "/")`, or ' +
        'use `Path.startsWith`.',
    );
    expect(advice('suffix', true)).toBe(
      'A host suffix check also accepts `evilexample.com` for `example.com`. Compare `host ' +
        '== domain || host.endsWith(".$domain")`.',
    );
    expect(advice('origin', false)).toBe(
      'A URL prefix without a boundary also accepts `http://localhost.attacker.example`. ' +
        'Parse the value and compare `URI.getHost()` or the origin for equality.',
    );
  });
});
