import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import type { EngineStart } from '../../../../../shared/engine/engine-run.mts';
import type { LintPlan } from '../../typed/lint-plan.mts';
import { TEST_CATEGORIES } from '../lint-arguments.mts';
import { createTemporaries, javaPlan, lint, writeFiles } from '../test-support/lint-project.mts';
import { engineLint, engineLintReason } from './engine-lint.mts';

const temporaries = createTemporaries();
const ENGINE = { NITPICKER_ENGINE: process.execPath };

function fakeJdk(root: string, version: string): string {
  const home = path.join(root, 'jdk');
  writeFiles(home, { 'bin/javac': '', release: `JAVA_VERSION="${version}"\n` });
  mkdirSync(path.join(home, 'jmods'));
  return path.join(home, 'bin/javac');
}

function project(version = '21.0.5', options: Partial<LintPlan> = {}): LintPlan {
  const root = temporaries.directory();
  writeFiles(root, { 'src/main/java/demo/A.java': 'class A {}\n' });
  return javaPlan(root, { javac: fakeJdk(root, version), ...options });
}

function reporting(report: unknown, seen: string[][] = []): EngineStart {
  return (args) => {
    seen.push([...args]);
    const out = args[args.indexOf('--out') + 1] ?? '';
    writeFileSync(out, JSON.stringify(report));
    return { status: 0, stdout: '', stderr: '' };
  };
}

function file(plan: LintPlan, name: string): string {
  return path.join(plan.basedir, 'src/main/java/demo', name);
}

function report(plan: LintPlan): unknown {
  return {
    schemaVersion: 1,
    findings: [
      {
        file: file(plan, 'A.java'),
        rule: 'rawtypes',
        line: 3,
        column: 0,
        message: 'found raw type: List',
      },
      {
        file: file(plan, 'A.java'),
        rule: 'deprecation',
        line: 4,
        column: 0,
        message: 'old() in B has been deprecated',
      },
      {
        file: file(plan, 'B.java'),
        rule: 'unchecked',
        line: 5,
        column: 0,
        message: 'unchecked cast',
      },
      {
        file: file(plan, 'A.java'),
        rule: 'dep-ann',
        line: 6,
        column: 0,
        message: 'deprecated item is not annotated with @Deprecated',
      },
    ],
    handBacks: [
      { file: file(plan, 'B.java'), rules: ['unchecked'], reason: 'not-answered' },
      { file: file(plan, 'C.java'), rules: ['deprecation'], reason: 'not-answered' },
      { file: file(plan, 'D.java'), reason: 'unparsed' },
    ],
  };
}

const UNKNOWN_JAVAC =
  'the lint compile runs an unknown javac, and the engine matches javac 21 and 25';

describe('engineLint', () => {
  afterEach(() => {
    temporaries.remove();
  });

  it("writes javac's warning lines for the answered files and hands the rest back to javac", () => {
    const plan = project();
    const seen: string[][] = [];
    const answer = engineLint(
      plan,
      ['A', 'B', 'C', 'D'].map((name) => file(plan, `${name}.java`)),
      {
        environment: ENGINE,
        run: reporting(report(plan), seen),
        log: () => undefined,
      },
    );

    expect(answer).toEqual({
      warnings: [
        'src/main/java/demo/A.java:3: warning: [rawtypes] found raw type: List\n',
        'src/main/java/demo/A.java:4: warning: [deprecation] old() in B has been deprecated\n',
        'src/main/java/demo/A.java:6: warning: [dep-ann] deprecated item is not annotated with @Deprecated\n',
      ].join(''),
      handed: [file(plan, 'B.java'), file(plan, 'C.java'), file(plan, 'D.java')],
    });
    const work = path.join(plan.cacheDirectory, 'engine-lint');
    expect(seen[0]).toEqual([
      '--files',
      path.join(work, 'files.txt'),
      '--rules',
      '_JavacLint',
      '--classpath',
      path.join(work, 'classpath.txt'),
      '--release',
      '17',
      '--encoding',
      'UTF-8',
      '--jdk',
      path.join(plan.basedir, 'jdk'),
      '--out',
      path.join(work, 'report.json'),
    ]);
  });

  it('keeps to the categories of the test compile, which leaves out deprecation', () => {
    const plan = { ...project(), lintCategories: TEST_CATEGORIES };
    const answer = engineLint(
      plan,
      ['A', 'B', 'D'].map((name) => file(plan, `${name}.java`)),
      {
        environment: ENGINE,
        run: reporting(report(plan)),
        log: () => undefined,
      },
    );

    expect(answer?.warnings).toBe(
      [
        'src/main/java/demo/A.java:3: warning: [rawtypes] found raw type: List\n',
        'src/main/java/demo/A.java:6: warning: [dep-ann] deprecated item is not annotated with @Deprecated\n',
      ].join(''),
    );
    expect(answer?.handed).toEqual([file(plan, 'B.java'), file(plan, 'D.java')]);
  });

  it('leaves the whole compile to javac without an engine or when the engine fails', () => {
    const plan = project();
    const logged: string[] = [];
    const failed: EngineStart = () => ({ status: 2, stdout: '', stderr: 'broken' });
    const hooks = { log: (text: string) => logged.push(text) };

    expect(
      engineLint(plan, [file(plan, 'A.java')], {
        ...hooks,
        environment: { NITPICKER_ENGINE: 'off' },
      }),
    ).toBeUndefined();
    expect(
      engineLint(plan, [file(plan, 'A.java')], { ...hooks, environment: ENGINE, run: failed }),
    ).toBeUndefined();
    expect(
      engineLint(plan, [file(plan, 'A.java')], {
        ...hooks,
        environment: ENGINE,
        run: reporting({}),
      }),
    ).toBeUndefined();
    const garbled: EngineStart = (args) => {
      writeFileSync(args[args.indexOf('--out') + 1] ?? '', '{"findings": [');
      return { status: 0, stdout: '', stderr: '' };
    };
    expect(
      engineLint(plan, [file(plan, 'A.java')], { ...hooks, environment: ENGINE, run: garbled }),
    ).toBeUndefined();
    expect(logged).toEqual([
      'nitpicker: the engine could not stand in for the javac lint compile, javac runs it: broken\n',
      'nitpicker: the engine wrote a report nitpicker cannot read, javac runs the lint compile\n',
      'nitpicker: the engine could not stand in for the javac lint compile, javac runs it: SyntaxError: Unexpected end of JSON input\n',
    ]);
    expect(existsSync(path.join(plan.cacheDirectory, 'engine-lint'))).toBe(false);
  });

  it('does not stand in for another javac version, Lombok or an option it does not model', () => {
    const lombok = project();
    writeFiles(lombok.basedir, { 'lib/lombok-1.18.36.jar': '' });

    expect(engineLintReason(project('23.0.1'))).toBe(
      'the lint compile runs javac 23, and the engine matches javac 21 and 25',
    );
    expect(engineLintReason(project('1.8.0_402'))).toBe(
      'the lint compile runs javac 8, and the engine matches javac 21 and 25',
    );
    expect(engineLintReason(project('17.0.9'))).toBe(
      'the lint compile runs javac 17, and the engine matches javac 21 and 25',
    );
    expect(engineLintReason(project('25.0.1'))).toBeUndefined();
    expect(
      engineLintReason({
        ...lombok,
        processorPath: [path.join(lombok.basedir, 'lib/lombok-1.18.36.jar')],
      }),
    ).toBe('Lombok runs in the lint compile');
    const preview = project();
    expect(
      engineLintReason({
        ...preview,
        compiler: { ...preview.compiler, args: ['--enable-preview'] },
      }),
    ).toBe('the compiler option --enable-preview can change what javac reports');
    expect(engineLintReason({ ...project(), javac: 'javac' })).toBe(
      'it cannot read the JDK of javac',
    );
    expect(engineLintReason(project())).toBeUndefined();
  });

  it('names an unknown javac when the JDK has no release file', () => {
    const plan = project();
    rmSync(path.join(plan.basedir, 'jdk', 'release'));

    expect(engineLintReason(plan)).toBe(UNKNOWN_JAVAC);
  });

  it('names an unknown javac when the JDK has a release file without a version', () => {
    const plan = project();
    writeFileSync(path.join(plan.basedir, 'jdk', 'release'), 'IMPLEMENTOR="x"\n');

    expect(engineLintReason(plan)).toBe(UNKNOWN_JAVAC);
  });

  it('logs why javac runs the lint compile when the engine does not match it', () => {
    const plan = project('24.0.2');
    const logged: string[] = [];

    expect(
      engineLint(plan, [file(plan, 'A.java')], {
        environment: ENGINE,
        log: (text) => logged.push(text),
      }),
    ).toBeUndefined();
    expect(logged).toEqual([
      'nitpicker: the engine does not stand in for the javac lint compile, javac runs it: the lint compile runs javac 24, and the engine matches javac 21 and 25\n',
    ]);
  });

  it.each([
    ['21.0.5', 'synchronization', 'identity'],
    ['25.0.1', 'identity', 'synchronization'],
  ])('on javac %s keeps the value-based lock rows as %s, not %s', (version, kept, dropped) => {
    const plan = project(version);
    const row = (rule: string, line: number): unknown => ({
      file: file(plan, 'A.java'),
      rule,
      line,
      column: 0,
      message: 'attempt to synchronize on an instance of a value-based class',
    });
    const answer = engineLint(plan, [file(plan, 'A.java')], {
      environment: ENGINE,
      run: reporting({
        schemaVersion: 1,
        findings: [row(kept, 3), row(dropped, 4)],
        handBacks: [],
      }),
      log: () => undefined,
    });

    expect(answer).toEqual({
      warnings: `src/main/java/demo/A.java:3: warning: [${kept}] attempt to synchronize on an instance of a value-based class\n`,
      handed: [],
    });
  });
});

const FIXTURES = path.resolve(
  import.meta.dirname,
  '../../../../../engine/tests/fixtures/javac-lint',
);
const BUILT =
  findEngine(process.env) !== undefined && engineLintReason(javaPlan(FIXTURES)) === undefined;

function headers(lines: readonly string[] | undefined): string[] {
  return (lines ?? []).filter((line) => line.includes(': warning: [')).sort();
}

describe.runIf(BUILT)('the lint compile with the engine', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
    temporaries.remove();
  });

  it('reports what javac alone reports, with javac only on the files the engine hands back', () => {
    const root = temporaries.directory();
    const sources = [
      ...['unchecked/u', 'defaults/d'].flatMap((folder) =>
        readdirSync(path.join(FIXTURES, folder)).map((name) => [folder, name]),
      ),
      ['raw/p', 'Places.java'],
      ['raw/p', 'ClassArguments.java'],
    ];
    writeFiles(
      root,
      Object.fromEntries(
        sources.map(([folder = '', name = '']) => [
          `src/main/java/${path.basename(folder)}/${name}`,
          readFileSync(path.join(FIXTURES, folder, name)),
        ]),
      ),
    );
    const plan = javaPlan(root, {
      compiler: { release: '21', source: undefined, target: undefined, args: [] },
    });
    const engine = { environment: process.env, log: () => undefined };
    const alone = lint(plan, undefined);
    const answer = engineLint(plan, plan.sources, engine);
    const both = lint(plan, undefined, engine);

    expect(alone.failure).toBeUndefined();
    const handed = answer?.handed ?? [];
    expect(handed.length > 0 && handed.length < plan.sources.length).toBe(true);
    expect(headers(both.report)).toEqual(headers(alone.report));
  });
});
