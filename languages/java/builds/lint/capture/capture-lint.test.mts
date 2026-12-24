import { spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import type { LintPlan } from '../../typed/lint-plan.mts';
import { runJavacLint } from '../javac-lint-runner.mts';
import { JAVAC, createTemporaries, javaPlan, writeFiles } from '../test-support/lint-project.mts';
import { answeredWith, capturedLint } from './capture-lint.mts';

const temporaries = createTemporaries();
const STAMP = 'stamp-of-this-build';
function sourceOf(name: string, ...body: string[]): string {
  const lines = ['package demo;', 'import java.util.List;', ...body, `class ${name} {`];
  return [...lines, '  List names;', '}', ''].join('\n');
}

const PLAIN = sourceOf('Plain');
const SUPPRESSED = sourceOf('Quiet', '@SuppressWarnings("rawtypes")');
const NAMED = sourceOf(
  'Named',
  'interface K { String RAW = "rawtypes"; }',
  '@SuppressWarnings(K.RAW)',
);
const JOINED = sourceOf('Joined', '@SuppressWarnings("raw" + "types")');
const JAVAC_TIMEOUT_MS = 60_000;
const ESCAPED = sourceOf('Escaped', '@SuppressWarnings("\\u0072awtypes")');
const UNRELATED = sourceOf('Other', '@SuppressWarnings({"serial", "value = x"})');

afterEach(() => {
  temporaries.remove();
});

function compiled(root: string, plan: LintPlan, args: readonly string[] = []): string {
  const log = path.join(root, 'capture/compileJava.log');
  const result = spawnSync(
    JAVAC,
    [
      '-Xlint:rawtypes,unchecked,deprecation,removal,cast',
      '-Xmaxwarns',
      '100000',
      '-d',
      path.join(root, 'out'),
      ...args,
      ...plan.sources,
    ],
    { encoding: 'utf8', timeout: JAVAC_TIMEOUT_MS },
  );
  writeFiles(root, { 'capture/compileJava.log': result.stderr + result.stdout });
  return log;
}

function captured(files: Readonly<Record<string, string>>, args: readonly string[] = []) {
  const root = temporaries.directory();
  writeFiles(
    root,
    Object.fromEntries(
      Object.entries(files).map(([name, text]) => [`src/main/java/demo/${name}.java`, text]),
    ),
  );
  const plan = javaPlan(root, { compiler: { release: '21', args: [...args] } });
  const log = compiled(root, plan);
  const marker = path.join(root, 'capture/compileJava.executed');
  writeFileSync(marker, STAMP);
  return {
    root,
    marker,
    plan: { ...plan, capture: { stamp: STAMP, logs: [{ log, marker }] } },
  };
}

function headers(text: string): string[] {
  return text.split('\n').filter((line) => /: warning: \[/u.test(line));
}

describe('capturedLint', () => {
  it('reads the project compile warnings of the listed sources with report paths', () => {
    const { plan } = captured({ Plain: PLAIN });
    const result = capturedLint(plan, plan.sources);

    expect(result?.handed).toEqual([]);
    expect(headers(result?.warnings ?? '')).toEqual([
      'src/main/java/demo/Plain.java:4: warning: [rawtypes] found raw type: List',
    ]);
  });

  it('hands back files that suppress a lint category, whatever the suppression names', () => {
    const files = {
      Plain: PLAIN,
      Quiet: SUPPRESSED,
      Named: NAMED,
      Other: UNRELATED,
      Joined: JOINED,
      Escaped: ESCAPED,
    };
    const { plan, root } = captured(files);
    const result = capturedLint(plan, plan.sources);
    const at = (name: string): string => path.join(root, `src/main/java/demo/${name}.java`);

    expect(result?.handed).toEqual(['Escaped', 'Joined', 'Named', 'Quiet'].map(at));
    expect(headers(result?.warnings ?? '').map((line) => line.split(':')[0])).toEqual([
      'src/main/java/demo/Other.java',
      'src/main/java/demo/Plain.java',
    ]);
  });

  it('leaves out warnings of other categories and of files that are not listed', () => {
    const { plan } = captured({ Plain: PLAIN, Other: UNRELATED });
    const [only] = plan.sources.filter((file) => file.endsWith('Plain.java'));
    const result = capturedLint({ ...plan, lintCategories: '-Xlint:cast' }, only ? [only] : []);

    expect(result?.warnings).toBe('');
  });

  it('answers nothing when the compile did not run in this build', () => {
    const { plan, marker } = captured({ Plain: PLAIN });
    writeFileSync(marker, 'stamp-of-an-earlier-build');

    expect(capturedLint(plan, plan.sources)).toBeUndefined();
  });

  it('answers nothing without a capture in the plan or with an option that changes the output', () => {
    const { plan } = captured({ Plain: PLAIN });
    const { capture: _capture, ...bare } = plan;
    const raw = { ...plan, compiler: { ...plan.compiler, args: ['-XDrawDiagnostics'] } };

    expect([capturedLint(bare, plan.sources), capturedLint(raw, plan.sources)]).toEqual([
      undefined,
      undefined,
    ]);
  });

  it('answers nothing when the log holds a warning it cannot read', () => {
    const { plan, root } = captured({ Plain: PLAIN });
    const log = path.join(root, 'capture/compileJava.log');
    writeFileSync(
      log,
      `${readFileSync(log, 'utf8')}${path.join(root, 'A.java')}:3: 警告: [rawtypes] x\n`,
    );

    expect(capturedLint(plan, plan.sources)).toBeUndefined();
  });
});

describe('the lint run with a capture', () => {
  it('writes the captured warnings and runs javac only on the files that suppress', () => {
    const { plan, root } = captured({ Plain: PLAIN, Quiet: SUPPRESSED });
    const calls: string[][] = [];
    const spawn = (_javac: string, args: string[]): unknown => {
      if (args.some((arg) => arg.startsWith('@'))) {
        calls.push(args);
      }
      return spawnSync(JAVAC, args, { encoding: 'utf8', timeout: JAVAC_TIMEOUT_MS });
    };
    const reportDir = path.join(root, 'target/nitpicker');
    mkdirSync(reportDir, { recursive: true });
    runJavacLint(
      { ...plan, spawn },
      {
        reportDir,
        baselineRoot: undefined,
        engine: { environment: { NITPICKER_ENGINE: 'off' }, log: () => undefined },
      },
    );
    const report = readFileSync(path.join(reportDir, 'javac-lint.txt'), 'utf8');

    expect(
      headers(report)
        .map((line) => line.split(':')[0])
        .toSorted((left, right) => (left ?? '').localeCompare(right ?? '')),
    ).toEqual(['src/main/java/demo/Plain.java', 'src/main/java/demo/Quiet.java']);
    expect(calls).toHaveLength(1);
  });

  it('starts no javac when no file suppresses a lint category', () => {
    const { plan, root } = captured({ Plain: PLAIN });
    const spawn = (_javac: string, args: string[]): unknown => {
      if (args.some((arg) => arg.startsWith('@'))) {
        throw new Error('javac must not compile');
      }
      return spawnSync(JAVAC, args, { encoding: 'utf8', timeout: JAVAC_TIMEOUT_MS });
    };
    const reportDir = path.join(root, 'target/nitpicker');
    mkdirSync(reportDir, { recursive: true });
    runJavacLint(
      { ...plan, spawn },
      {
        reportDir,
        baselineRoot: undefined,
        engine: { environment: { NITPICKER_ENGINE: 'off' }, log: () => undefined },
      },
    );

    expect(headers(readFileSync(path.join(reportDir, 'javac-lint.txt'), 'utf8'))).toHaveLength(1);
  });
});

describe('answeredWith', () => {
  const asked: string[][] = [];
  function capturedAs(files: readonly string[]) {
    asked.push([...files]);
    return { warnings: 'captured\n', handed: ['Left.java'] };
  }

  it('asks the capture for every source when the engine answered nothing', () => {
    asked.length = 0;
    expect(answeredWith(undefined, ['A.java', 'B.java'], capturedAs)).toEqual({
      warnings: 'captured\n',
      handed: ['Left.java'],
      needed: [],
    });
    expect(asked).toEqual([['A.java', 'B.java']]);
  });

  it('keeps the engine answer when it handed nothing back or the capture cannot answer', () => {
    asked.length = 0;
    const whole = { warnings: 'engine\n', handed: [], needed: [] };
    const partial = { warnings: 'engine\n', handed: ['A.java'], needed: [] };

    expect(answeredWith(whole, ['A.java'], capturedAs)).toBe(whole);
    expect(answeredWith(partial, ['A.java'], () => undefined)).toBe(partial);
    expect(asked).toEqual([]);
  });

  it('adds the capture warnings for the files the engine handed back', () => {
    asked.length = 0;
    const partial = { warnings: 'engine\n', handed: ['A.java'], needed: [] };

    expect(answeredWith(partial, ['A.java', 'B.java'], capturedAs)).toEqual({
      warnings: 'engine\ncaptured\n',
      handed: ['Left.java'],
      needed: [],
    });
    expect(asked).toEqual([['A.java']]);
  });

  it('drops the capture warnings for casts the engine found needed', () => {
    const needed = ['A.java:3: warning: [cast] redundant cast to List'];
    const kept = 'A.java:4: warning: [cast] redundant cast to List\n';

    expect(
      answeredWith({ warnings: 'engine\n', handed: ['A.java'], needed }, ['A.java'], () => ({
        warnings: `${needed.join('')}\n${kept}`,
        handed: ['Left.java'],
      })),
    ).toEqual({ warnings: `engine\n${kept}`, handed: ['Left.java'], needed });
  });
});
