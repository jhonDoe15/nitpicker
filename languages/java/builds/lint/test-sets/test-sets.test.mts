import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import {
  RAW_NAMES,
  compileClasses,
  createTemporaries,
  javaPlan,
  lint,
  warningHeaders,
  writeFiles,
} from '../test-support/lint-project.mts';

const temporaries = createTemporaries();
const SUPPORT = 'package demo;\nclass Support {\n  java.util.List names;\n}\n';
const RECORD = 'package demo;\nrecord Shape(java.util.List names) {}\n';

function lintedSets(
  releases: Readonly<Record<string, string>>,
  files: Readonly<Record<string, string>>,
  shared: Readonly<Record<string, readonly string[]>> = {},
): { report: string[]; failure: string | undefined } {
  const root = temporaries.directory();
  writeFiles(root, { 'src/main/java/demo/A.java': 'package demo;\nclass A {}\n', ...files });
  const plan = javaPlan(root);
  compileClasses(plan);
  const tests = Object.entries(releases).map(([name, release]) => ({
    name,
    sources: [
      ...Object.keys(files).filter((file) => file.startsWith(`src/${name}/`)),
      ...(shared[name] ?? []),
    ].map((file) => path.join(root, file)),
    generatedSources: [],
    classDirectory: path.join(root, 'target', name),
    classpath: [plan.classDirectory],
    processorPath: [],
    compiler: { release, args: [] },
  }));
  lint({ ...plan, tests }, undefined);
  const report = path.join(root, 'target/nitpicker/javac-lint-test.txt');
  const failure = path.join(root, 'target/nitpicker/javac-lint-test-failed.txt');
  return {
    report: existsSync(report) ? warningHeaders(readFileSync(report, 'utf8').split('\n')) : [],
    failure: existsSync(failure) ? readFileSync(failure, 'utf8').split('\n')[0] : undefined,
  };
}

describe('the lint of several test source sets', () => {
  afterEach(() => {
    temporaries.remove();
  });

  it('compiles each set with its own release, also when two sets hold the same class', () => {
    const { report, failure } = lintedSets(
      { test: '11', testJava17: '17' },
      {
        'src/test/java/demo/Support.java': SUPPORT,
        'src/testJava17/java/demo/Support.java': SUPPORT,
        'src/testJava17/java/demo/Shape.java': RECORD,
      },
    );

    expect(failure).toBeUndefined();
    expect(report).toEqual([
      'src/test/java/demo/Support.java:3: warning: [rawtypes] found raw type: List',
      'src/testJava17/java/demo/Shape.java:2: warning: [rawtypes] found raw type: List',
      'src/testJava17/java/demo/Support.java:3: warning: [rawtypes] found raw type: List',
    ]);
  });

  it('reports a file that two sets share once, with every warning on one line', () => {
    const file = 'src/shared/java/demo/Shared.java';
    const { report, failure } = lintedSets(
      { integrationTest: '17', test: '17' },
      {
        [file]: 'package demo;\nclass Shared {\n  java.util.List a; java.util.List b;\n}\n',
        'src/integrationTest/java/demo/One.java': 'package demo;\nclass One extends Shared {}\n',
        'src/test/java/demo/Two.java': 'package demo;\nclass Two extends Shared {}\n',
      },
      { integrationTest: [file], test: [file] },
    );
    const warning = `${file}:3: warning: [rawtypes] found raw type: List`;

    expect(failure).toBeUndefined();
    expect(report).toEqual([warning, warning]);
  });

  it('keeps the warnings of the other sets when one does not compile', () => {
    const { report, failure } = lintedSets(
      { broken: '17', test: '17' },
      {
        'src/broken/java/demo/B.java': 'package demo;\nclass B { Missing missing; }\n',
        'src/test/java/demo/A.java': RAW_NAMES,
      },
    );

    expect(report).toHaveLength(1);
    expect(failure).toBe('src/broken/java/demo/B.java:2: error: cannot find symbol');
  });
});
