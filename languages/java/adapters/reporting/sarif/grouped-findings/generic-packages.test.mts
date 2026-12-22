import { describe, expect, it } from 'vitest';
import type { SarifResult } from '../../../jpa/jpa-types.mts';
import { withGenericPackagesOnce } from './generic-packages.mts';

const RULE = 'GenericPackageName';
const MESSAGE = 'Name this package for what it holds.';

const sources = new Map([
  ['m/src/main/java/a/b/util/One.java', 'package a.b.util;\nclass One {}\n'],
  ['m/src/main/java/a/b/util/Two.java', 'package a.b.util;\nclass Two {}\n'],
  ['m/src/main/java/a/b/helpers/Three.java', 'package a.b.helpers;\nclass Three {}\n'],
  ['n/src/main/java/a/b/util/Four.java', 'package a.b.util;\nclass Four {}\n'],
  [
    'm/src/main/java/a/b/util/Five.java',
    '/*\n package old.legacy;\n*/\n@Deprecated package a.b.util;\n',
  ],
  ['app/mysrc/a/b/util/Six.java', 'package a.b.util;\n'],
  ['lib/mysrc/a/b/util/Seven.java', 'package a.b.util;\n'],
  ['Lonely.java', 'package a.b.util;\n'],
  ['Other.java', 'package a.b.util;\n'],
  ['src/main/java/a/b/util/Rootless.java', 'package a.b.util;\n'],
  ['src/main/java/a/b/util/Rootless2.java', 'package a.b.util;\n'],
  ['odd/Misplaced.java', 'package a.b.util;\n'],
  ['odd/Misplaced2.java', 'package a.b.util;\n'],
  ...Array.from({ length: 7 }, (_, index): [string, string] => [
    `many/src/main/java/a/b/util/F${String(index)}.java`,
    'package a.b.util;\n',
  ]),
]);

function finding(uri: string, ruleId = RULE): SarifResult {
  return {
    ruleId,
    message: { text: MESSAGE },
    locations: [{ physicalLocation: { artifactLocation: { uri } } }],
    partialFingerprints: { 'nitpicker/subject': MESSAGE },
  };
}

function resultsOf(results: readonly SarifResult[]): readonly SarifResult[] {
  return (
    withGenericPackagesOnce({ runs: [{ results }] }, (file) => sources.get(file)).runs?.[0]
      ?.results ?? []
  );
}

function urisOf(results: readonly SarifResult[]): (string | undefined)[] {
  return results.map((result) => result.locations?.[0]?.physicalLocation?.artifactLocation?.uri);
}

describe('withGenericPackagesOnce', () => {
  it('reports a package declared in two files once, at the first path, naming the other', () => {
    const results = resultsOf([
      finding('m/src/main/java/a/b/util/Two.java'),
      finding('m/src/main/java/a/b/util/One.java'),
    ]);
    expect(urisOf(results)).toEqual(['m/src/main/java/a/b/util/One.java']);
    expect(results[0]?.message?.text).toBe(
      `${MESSAGE} The package a.b.util is declared in 1 other file: m/src/main/java/a/b/util/Two.java.`,
    );
  });

  it('gives the same finding whatever order the files come in', () => {
    const files = ['m/src/main/java/a/b/util/One.java', 'm/src/main/java/a/b/util/Two.java'];
    const forward = resultsOf(files.map((file) => finding(file)));
    const backward = resultsOf(files.toReversed().map((file) => finding(file)));
    expect(backward).toEqual(forward);
  });

  it('reports two different generic packages as two findings', () => {
    const results = resultsOf([
      finding('m/src/main/java/a/b/util/One.java'),
      finding('m/src/main/java/a/b/helpers/Three.java'),
    ]);
    expect(urisOf(results)).toEqual([
      'm/src/main/java/a/b/util/One.java',
      'm/src/main/java/a/b/helpers/Three.java',
    ]);
    expect(results.map((result) => result.message?.text)).toEqual([MESSAGE, MESSAGE]);
  });

  it('reports the same package once per module', () => {
    const results = resultsOf([
      finding('m/src/main/java/a/b/util/One.java'),
      finding('n/src/main/java/a/b/util/Four.java'),
    ]);
    expect(urisOf(results)).toHaveLength(2);
  });

  it('reads the package past comments and annotations', () => {
    const results = resultsOf([
      finding('m/src/main/java/a/b/util/Five.java'),
      finding('m/src/main/java/a/b/util/One.java'),
    ]);
    expect(urisOf(results)).toEqual(['m/src/main/java/a/b/util/Five.java']);
  });

  it('keeps modules apart when their source folders have no src segment', () => {
    const results = resultsOf([
      finding('app/mysrc/a/b/util/Six.java'),
      finding('lib/mysrc/a/b/util/Seven.java'),
    ]);
    expect(urisOf(results)).toHaveLength(2);
  });

  it('groups files outside a src folder by the folder above the package path', () => {
    const results = resultsOf([
      finding('Lonely.java'),
      finding('Other.java'),
      finding('odd/Misplaced.java'),
      finding('odd/Misplaced2.java'),
    ]);

    expect(urisOf(results)).toEqual(['Lonely.java', 'odd/Misplaced.java']);
  });

  it('groups files of a project whose src folder is at the root', () => {
    const results = resultsOf([
      finding('src/main/java/a/b/util/Rootless2.java'),
      finding('src/main/java/a/b/util/Rootless.java'),
    ]);

    expect(urisOf(results)).toEqual(['src/main/java/a/b/util/Rootless.java']);
  });

  it('lists five other files and counts the rest', () => {
    const files = Array.from(
      { length: 7 },
      (_, index) => `many/src/main/java/a/b/util/F${String(index)}.java`,
    );

    const results = resultsOf(files.map((file) => finding(file)));

    expect(results.map((result) => result.message?.text)).toEqual([
      `${MESSAGE} The package a.b.util is declared in 6 other files: ${files.slice(1, 6).join(', ')} and 1 more.`,
    ]);
  });

  it('merges findings that have no message text', () => {
    const bare = (uri: string): SarifResult => ({
      ruleId: RULE,
      locations: [{ physicalLocation: { artifactLocation: { uri } } }],
    });

    const results = resultsOf([
      bare('m/src/main/java/a/b/util/One.java'),
      bare('m/src/main/java/a/b/util/Two.java'),
    ]);

    expect(results.map((result) => result.message?.text)).toEqual([
      ' The package a.b.util is declared in 1 other file: m/src/main/java/a/b/util/Two.java.',
    ]);
  });

  it('keeps a log without runs and a run without results as they are', () => {
    const noResults = { runs: [{}] };

    expect(withGenericPackagesOnce({}, () => undefined)).toEqual({ runs: [] });
    expect(withGenericPackagesOnce(noResults, () => undefined)).toEqual({
      runs: [{ results: [] }],
    });
  });

  it('leaves other rules and findings whose package cannot be read as they are', () => {
    const other = finding('m/src/main/java/a/b/util/One.java', 'UnusedPrivateField');
    const unread = finding('m/src/main/java/a/b/util/Gone.java');
    expect(resultsOf([other, unread, other, unread])).toEqual([other, unread, other, unread]);
  });
});
