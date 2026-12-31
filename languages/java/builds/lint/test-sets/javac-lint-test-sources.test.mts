import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  compileClasses,
  javaPlan,
  lint,
  createTemporaries,
  warningHeaders,
  writeFiles,
} from '../test-support/lint-project.mts';

const temporaries = createTemporaries();

describe('runJavacLint on test sources', () => {
  beforeEach(() => {
    vi.stubEnv('JAVA_TOOL_OPTIONS', undefined);
    vi.stubEnv('NITPICKER_ENGINE', 'off');
  });

  afterEach(() => {
    vi.unstubAllEnvs();
    temporaries.remove();
  });

  it('lints the test sources against the main classes and the test class path into their own report', () => {
    const head = temporaries.directory();
    writeFiles(head, {
      'src/main/java/demo/Box.java': 'package demo;\npublic class Box<T> {\n  public T value;\n}\n',
      'src/test/java/demo/BoxTest.java': [
        'package demo;',
        'class BoxTest {',
        '  Box raw;',
        '  @SuppressWarnings("unchecked")',
        '  Box<String> typed(Object value) {',
        '    return (Box<String>) value;',
        '  }',
        '}',
        '',
      ].join('\n'),
    });
    const plan = javaPlan(head);
    compileClasses(plan);
    const reportDir = path.join(head, 'target/nitpicker');
    const test = {
      name: 'test',
      sources: [path.join(head, 'src/test/java/demo/BoxTest.java')],
      generatedSources: [],
      classDirectory: path.join(head, 'target/test-classes'),
      classpath: [plan.classDirectory],
      processorPath: [],
      compiler: plan.compiler,
    };

    expect(lint({ ...plan, tests: [test] }, undefined)).toEqual({
      report: [''],
      failure: undefined,
    });
    expect(
      warningHeaders(readFileSync(path.join(reportDir, 'javac-lint-test.txt'), 'utf8').split('\n')),
    ).toEqual([
      'src/test/java/demo/BoxTest.java:3: warning: [rawtypes] found raw type: Box',
      'src/test/java/demo/BoxTest.java:6: warning: [unchecked] unchecked cast',
    ]);
    expect(existsSync(path.join(reportDir, 'javac-lint-test-failed.txt'))).toBe(false);
  });

  it('writes the test compile output to the test failure report and removes a stale test report', () => {
    const head = temporaries.directory();
    writeFiles(head, {
      'src/main/java/demo/A.java': 'package demo;\nclass A {}\n',
      'src/test/java/demo/ATest.java': 'package demo;\nclass ATest { Missing missing; }\n',
    });
    const plan = javaPlan(head);
    const reportDir = path.join(head, 'target/nitpicker');
    writeFiles(reportDir, { 'javac-lint-test.txt': 'stale' });
    const test = {
      name: 'test',
      sources: [path.join(head, 'src/test/java/demo/ATest.java')],
      generatedSources: [],
      classDirectory: path.join(head, 'target/test-classes'),
      classpath: [],
      processorPath: [],
      compiler: plan.compiler,
    };
    lint({ ...plan, tests: [test] }, undefined);

    expect({
      report: existsSync(path.join(reportDir, 'javac-lint-test.txt')),
      failure: readFileSync(path.join(reportDir, 'javac-lint-test-failed.txt'), 'utf8').split(
        '\n',
      )[0],
    }).toEqual({
      report: false,
      failure: 'src/test/java/demo/ATest.java:2: error: cannot find symbol',
    });
  });

  it.each([
    ['main', 'src/main/java/demo/Holder.java', 'javac-lint.txt'],
    ['test', 'src/test/java/demo/Holder.java', 'javac-lint-test.txt'],
  ])('keeps the javac finding under a bare @SuppressWarnings in %s sources', (_, file, report) => {
    const members = {
      rawtypes: ['  java.util.List raw;', 3],
      unchecked: [
        '  java.util.List<String> typed(Object o) {\n    return (java.util.List<String>) o;\n  }',
        4,
      ],
      cast: ['  int same(int value) {\n    return (int) value;\n  }', 4],
    };
    const head = temporaries.directory();
    const sources = Object.entries(members).map(([rule, [member]]) =>
      [
        'package demo;',
        `class ${rule}Holder {`,
        `  @SuppressWarnings("${rule}")`,
        member,
        '}',
        '',
      ].join('\n'),
    );
    const names = Object.keys(members);
    writeFiles(head, {
      'src/main/java/demo/A.java': 'package demo;\nclass A {}\n',
      ...Object.fromEntries(
        names.map((rule, index) => [file.replace('Holder', `${rule}Holder`), sources[index]]),
      ),
    });
    const plan = javaPlan(head);
    compileClasses(plan);
    const testFiles = names.map((rule) => path.join(head, file.replace('Holder', `${rule}Holder`)));
    const test = {
      name: 'test',
      sources: testFiles,
      generatedSources: [],
      classDirectory: path.join(head, 'target/test-classes'),
      classpath: [plan.classDirectory],
      processorPath: [],
      compiler: plan.compiler,
    };
    lint(
      file.includes('/test/')
        ? { ...plan, tests: [test] }
        : { ...plan, sources: [...plan.sources, ...testFiles] },
      undefined,
    );

    expect(
      warningHeaders(
        readFileSync(path.join(head, 'target/nitpicker', report), 'utf8').split('\n'),
      ).map((header) =>
        (/^(.+\.java):\d+: warning: \[(\w+)\]/u.exec(header) ?? []).slice(1).join(' '),
      ),
    ).toEqual(names.map((rule) => `${file.replace('Holder', `${rule}Holder`)} ${rule}`).sort());
  });

  it('leaves deprecation out of the test lint and keeps removal', () => {
    const head = temporaries.directory();
    const body = [
      'package demo;',
      'class Old {',
      '  void run() {',
      '    new java.util.Date(2020, 1, 1);',
      '    new Integer(1);',
      '  }',
      '}',
      '',
    ].join('\n');
    writeFiles(head, {
      'src/main/java/demo/A.java': 'package demo;\nclass A {}\n',
      'src/test/java/demo/Old.java': body,
    });
    const plan = javaPlan(head);
    compileClasses(plan);
    const test = {
      name: 'test',
      sources: [path.join(head, 'src/test/java/demo/Old.java')],
      generatedSources: [],
      classDirectory: path.join(head, 'target/test-classes'),
      classpath: [plan.classDirectory],
      processorPath: [],
      compiler: plan.compiler,
    };
    lint({ ...plan, tests: [test] }, undefined);
    const rules = warningHeaders(
      readFileSync(path.join(head, 'target/nitpicker/javac-lint-test.txt'), 'utf8').split('\n'),
    ).map((header) => /\[(\w+)\]/u.exec(header)?.[1]);

    expect(rules).toEqual(['removal']);
  });
});
