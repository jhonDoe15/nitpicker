import { execFileSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { LintPlan } from '../typed/lint-plan.mts';
import type { EngineLintHooks } from './engine/engine-lint.mts';
import { zipOf } from '../../../../shared/test-support/archives/zip-writer.mts';
import {
  JAVAC,
  RAW_NAMES,
  baseCache,
  compileClasses,
  javaPlan,
  lint,
  namesWarning,
  rawTypeWarning,
  createTemporaries,
  warning,
  warningHeaders,
  writeFiles,
} from './test-support/lint-project.mts';

const temporaries = createTemporaries();

function engineAnswering(
  findings: readonly string[],
  handedBack: readonly string[],
  more: readonly Readonly<Record<string, string>>[] = [],
): EngineLintHooks {
  return {
    environment: { NITPICKER_ENGINE: process.execPath },
    log: () => undefined,
    run: (args) => {
      writeFileSync(
        args[args.indexOf('--out') + 1] ?? '',
        JSON.stringify({
          schemaVersion: 1,
          findings: [
            ...findings.map((file) => ({
              file,
              rule: 'rawtypes',
              message: 'found raw type: List',
            })),
            ...more,
          ].map((row) => ({ ...row, line: 3, column: 0 })),
          handBacks: handedBack.map((file) => ({
            file,
            rules: ['rawtypes'],
            reason: 'not-answered',
          })),
        }),
      );
      return { status: 0, stdout: '', stderr: '' };
    },
  };
}

function twoSources(second: string): { plan: LintPlan; first: string; other: string } {
  const root = temporaries.directory();
  writeFiles(root, { 'src/main/java/demo/A.java': RAW_NAMES, 'src/main/java/demo/B.java': second });
  const plan = javaPlan(root, { compiler: { release: '21' } });
  return {
    plan,
    first: path.join(root, 'src/main/java/demo/A.java'),
    other: path.join(root, 'src/main/java/demo/B.java'),
  };
}

describe('runJavacLint', () => {
  beforeEach(() => {
    vi.stubEnv('JAVA_TOOL_OPTIONS', undefined);
    vi.stubEnv('NITPICKER_ENGINE', 'off');
  });

  afterEach(() => {
    vi.unstubAllEnvs();
    temporaries.remove();
  });

  it('reports suppressed warnings, reads the project encoding and skips sources outside the module', () => {
    const root = temporaries.directory();
    const basedir = path.join(root, 'app');
    const latin = [
      'package demo;',
      'class A {',
      '  @SuppressWarnings(',
      '      "rawtypes")',
      '  java.util.List hidden;',
      '  int café = 1;',
      '  java.util.List names;',
      '}',
      '',
    ].join('\n');
    writeFiles(root, {
      'shared/demo/B.java': 'package demo;\nclass B { java.util.List names; }\n',
    });
    mkdirSync(path.join(basedir, 'src/main/java/demo'), { recursive: true });
    writeFileSync(path.join(basedir, 'src/main/java/demo/A.java'), Buffer.from(latin, 'latin1'));
    const plan = javaPlan(root, { basedir, compiler: { encoding: 'ISO-8859-1' } });
    const shared = path.join(root, 'shared/demo/B.java');

    expect(lint({ ...plan, sources: [...plan.sources, shared] }, undefined)).toEqual({
      report: [
        ...rawTypeWarning('src/main/java/demo/A.java', {
          line: 5,
          source: '  java.util.List hidden;',
          caret: '           ^',
        }),
        ...namesWarning('src/main/java/demo/A.java', 7),
        '2 warnings',
        '',
      ],
      failure: undefined,
    });
  });

  it('writes paths relative to the report root, the analysis root on Gradle', () => {
    const root = temporaries.directory();
    const basedir = path.join(root, 'app');
    writeFiles(basedir, { 'src/main/java/demo/A.java': RAW_NAMES });
    const plan = { ...javaPlan(root, { basedir }), reportRoot: root };

    expect(warningHeaders(lint(plan, undefined).report)).toEqual([
      warning('app/src/main/java/demo/A.java', 3),
    ]);
  });

  it('lints a module with a descriptor whole, ignoring the base report', () => {
    const base = temporaries.directory();
    const head = temporaries.directory();
    const sources = {
      'src/main/java/module-info.java': 'module demo {}\n',
      'src/main/java/demo/A.java': RAW_NAMES,
    };
    writeFiles(base, sources);
    writeFiles(head, sources);
    baseCache(javaPlan(base), ['stale']);

    expect(lint(javaPlan(head), base)).toEqual({
      report: [...namesWarning('src/main/java/demo/A.java'), '1 warning', ''],
      failure: undefined,
    });
  });

  it('compiles the generated sources with a module, without reporting their warnings', () => {
    const head = temporaries.directory();
    writeFiles(head, {
      'src/main/java/module-info.java': 'module demo {}\n',
      'src/main/java/demo/A.java':
        'package demo;\nclass A {\n  java.util.List names = demo.made.Made.names();\n}\n',
      'target/generated-sources/annotations/demo/made/Made.java':
        'package demo.made;\npublic class Made {\n  public static java.util.List names() {\n    return null;\n  }\n}\n',
    });
    const generatedSources = [path.join(head, 'target/generated-sources/annotations')];

    expect(lint(javaPlan(head, { generatedSources }), undefined)).toEqual({
      report: [
        ...rawTypeWarning('src/main/java/demo/A.java', {
          line: 3,
          source: '  java.util.List names = demo.made.Made.names();',
          caret: '           ^',
        }),
        '2 warnings',
        '',
      ],
      failure: undefined,
    });
  });

  it('compiles a generated source once when the project lists it among its sources', () => {
    const head = temporaries.directory();
    writeFiles(head, {
      'src/main/java/module-info.java': 'module demo {}\n',
      'src/main/java/demo/A.java':
        'package demo;\nclass A {\n  Object made = new demo.made.Made();\n}\n',
      'target/generated-sources/annotations/demo/made/Made.java':
        'package demo.made;\npublic class Made {}\n',
    });
    const generated = path.join(head, 'target/generated-sources/annotations');
    const plan = javaPlan(head, { generatedSources: [generated] });

    expect(
      lint(
        { ...plan, sources: [...plan.sources, path.join(generated, 'demo/made/Made.java')] },
        undefined,
      ),
    ).toEqual({ report: [''], failure: undefined });
  });

  const RAW_A = 'src/main/java/demo/A.java:3: warning: [rawtypes] found raw type: List';
  const RAW_B = 'src/main/java/demo/B.java:3: warning: [rawtypes] found raw type: List';
  it.each([
    ['answers every file', 'package demo;\nclass B { }\n', false, [RAW_A], false],
    [
      'hands a file back that javac lints',
      RAW_NAMES.replace('A', 'B'),
      true,
      [RAW_A, RAW_B],
      false,
    ],
    ['hands back a file javac cannot compile', 'class B {\n  int x =\n}\n', true, [], true],
  ])('lints with the engine when it %s', (_name, second, handsBack, headers, failed) => {
    const { plan, first, other } = twoSources(second);

    const { report, failure } = lint(
      plan,
      undefined,
      engineAnswering([first], handsBack ? [other] : []),
    );

    expect({ headers: warningHeaders(report), failed: failure !== undefined }).toEqual({
      headers,
      failed,
    });
  });

  it('drops the casts the engine found needed from what javac says of a handed back file', () => {
    const { plan, first, other } = twoSources(
      'package demo;\nclass B {\n  String a = (String) "a";\n  String b = (String) "b";\n}\n',
    );
    const casts = [{ file: other, rule: 'needed-cast', message: 'redundant cast to String' }];

    const { report } = lint(plan, undefined, engineAnswering([first], [other], casts));

    expect(warningHeaders(report)).toEqual([
      RAW_A,
      'src/main/java/demo/B.java:4: warning: [cast] redundant cast to String',
    ]);
  });

  it('writes the compiler output to the failure report when the lint compile fails', () => {
    const head = temporaries.directory();
    writeFiles(head, { 'src/main/java/demo/A.java': 'package demo;\nclass A {\n  int x =\n}\n' });

    expect(lint(javaPlan(head), undefined)).toEqual({
      report: undefined,
      failure: [
        'src/main/java/demo/A.java:4: error: illegal start of expression',
        '}',
        '^',
        '1 error',
        '',
      ],
    });
  });

  it('reads the warnings of a javac whose platform locale is not English', () => {
    vi.stubEnv('JAVA_TOOL_OPTIONS', '-Duser.language=de -Duser.country=DE');
    const head = temporaries.directory();
    writeFiles(head, { 'src/main/java/demo/A.java': RAW_NAMES });

    expect(warningHeaders(lint(javaPlan(head), undefined).report)).toEqual([
      warning('src/main/java/demo/A.java', 3),
    ]);
  });

  it('leaves the notice the JVM prints for its option variables out of the report', () => {
    const head = temporaries.directory();
    writeFiles(head, { 'src/main/java/demo/A.java': RAW_NAMES });
    const quiet = lint(javaPlan(head), undefined);
    vi.stubEnv('JAVA_TOOL_OPTIONS', '-Xss4m');
    vi.stubEnv('_JAVA_OPTIONS', '-Xss4m');

    expect(lint(javaPlan(head), undefined)).toEqual(quiet);
  });

  it('reads the options of an argument file in the compiler arguments, leaving out the ones that hide warnings', () => {
    const head = temporaries.directory();
    writeFiles(head, {
      'src/main/java/demo/A.java': RAW_NAMES,
      'config/javac.options': '# lint options\n-nowarn "-Xlint:none"\n-parameters\n',
    });
    const plan = javaPlan(head, { compiler: { args: ['@config/javac.options'] } });

    expect(warningHeaders(lint(plan, undefined).report)).toEqual([
      warning('src/main/java/demo/A.java', 3),
    ]);
  });

  it('writes a failure report when javac counts warnings it printed in a form it cannot read', () => {
    const head = temporaries.directory();
    writeFiles(head, {
      'src/main/java/demo/A.java': RAW_NAMES,
      'bin/javac':
        "#!/bin/sh\nprintf 'A.java:3:5: compiler.warn.raw.class.use: java.util.List\\n1 warning\\n' >&2\n",
    });
    chmodSync(path.join(head, 'bin/javac'), 0o755);

    expect(lint(javaPlan(head, { javac: path.join(head, 'bin/javac') }), undefined)).toEqual({
      report: undefined,
      failure: [
        'error: javac printed warnings in a form nitpicker cannot read',
        'A.java:3:5: compiler.warn.raw.class.use: java.util.List',
        '1 warning',
        '',
      ],
    });
  });

  it('retries with every library on the module path when a descriptor requires a plain jar', () => {
    const head = temporaries.directory();
    const library = temporaries.directory();
    writeFiles(library, {
      'src/lib/Greeter.java':
        'package lib;\npublic class Greeter {\n  public static String hi() { return "hi"; }\n}\n',
    });
    execFileSync(
      JAVAC,
      ['-d', path.join(library, 'classes'), path.join(library, 'src/lib/Greeter.java')],
      { timeout: 10_000 },
    );
    const jar = path.join(library, 'greeter-lib-1.0.jar');
    writeFileSync(
      jar,
      zipOf({
        'META-INF/MANIFEST.MF': 'Manifest-Version: 1.0\n',
        'lib/Greeter.class': readFileSync(path.join(library, 'classes/lib/Greeter.class')),
      }),
    );
    writeFiles(head, {
      'src/main/java/module-info.java': 'module demo {\n  requires greeter.lib;\n}\n',
      'src/main/java/demo/A.java':
        'package demo;\nclass A {\n  java.util.List names = java.util.List.of(lib.Greeter.hi());\n}\n',
    });

    expect(lint(javaPlan(head, { classpath: [jar] }), undefined)).toEqual({
      report: [
        ...rawTypeWarning('src/main/java/demo/A.java', {
          line: 3,
          source: '  java.util.List names = java.util.List.of(lib.Greeter.hi());',
          caret: '           ^',
        }),
        '1 warning',
        '',
      ],
      failure: undefined,
    });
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
