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

  it('leaves other rules and findings whose package cannot be read as they are', () => {
    const other = finding('m/src/main/java/a/b/util/One.java', 'UnusedPrivateField');
    const unread = finding('m/src/main/java/a/b/util/Gone.java');
    expect(resultsOf([other, unread, other, unread])).toEqual([other, unread, other, unread]);
  });
});
