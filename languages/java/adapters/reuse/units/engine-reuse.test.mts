import { chmodSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, afterEach, describe, expect, it, vi } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { engineOutput } from '../../../../../shared/engine/engine-files.mts';
import { readEngineLinesSync } from '../../../../../shared/engine/engine-rows.mts';
import { fieldOf, fieldsOf, listOf, parseJson } from '../../../../../shared/values/readers.mts';
import { collectEngineNotices } from '../../../../../shared/engine/notices/notice-scope.mts';
import { readJvmUnits } from '../../near-duplicates/jvm-trees.mts';
import { JAVA_COPIES, JAVA_FORMS } from '../../near-duplicates/tree/test-support/java-sources.mts';
import { readReusePart } from '../jvm-reuse-facts.mts';
import { createReuseProjects, JAVA_ROOT, SINGLE_PROJECT } from '../test-support/reuse-projects.mts';
import { engineReuse } from './engine-reuse.mts';

const { project } = createReuseProjects();

function varargsMethod(parameter: string, name: string): string {
  return `
  String ${name}(String path, ${parameter}) {
    StringBuilder url = new StringBuilder(path.length() + 16);
    url.append(path.startsWith("/") ? path : "/" + path);
    for (Object param : params) {
      url.append(url.indexOf("?") < 0 ? "?" : "&").append(String.valueOf(param).trim());
    }
    return url.toString();
  }`;
}

const VARARGS = `class Urls {${[
  varargsMethod('Object @Nullable ... params', 'buildUrl'),
  varargsMethod('final Object @Nullable @Other ... params', 'buildOther'),
  varargsMethod('@Nullable Object @org.jspecify.annotations.Nullable ... params', 'buildThird'),
  varargsMethod('Object... params', 'buildPlain'),
  varargsMethod('Object @Size(max = 4) ... params', 'buildSized'),
].join('\n')}
}
`;

const WIDE = `package com.example.wide;

import static java.lang.Math.max;
import java.util.List;
import java.util.function.Function;
import java.io.*;

public class Wide<T extends Comparable<T>> {
  private volatile int ticks;
  private static final String LABEL = "wide \\"quoted\\" 'text'";
  private final Function<Integer, Integer> twice = (value) -> value * 2;
  private final Runnable noop = () -> {};
  int[] numbers = {1, 2, 3};

  public int total(List<Integer> values, int... extra) throws IOException {
    int sum = 0x1F + 0b101 + 1_000;
    long wide = 10L + java.util.Objects.hash(values, java . lang . Math . PI, values.of.Any.hash);
    double ratio = 1.5e3;
    char letter = 'x';
    boolean flag = !(sum > 3) && (wide < 5 || ratio >= 2.0);
    outer:
    for (int index = 0, other = 1; index < values.size(); index++, other--) {
      for (Integer value : values) {
        if (value == null) {
          continue outer;
        } else if (value < 0) {
          break outer;
        } else {
          sum += value;
        }
      }
    }
    while (sum > 100) {
      sum -= 10;
    }
    do {
      sum++;
    } while (sum < 5);
    switch (sum) {
      case 1:
      case 2:
        sum = 0;
        break;
      default:
        sum = max(sum, ticks);
    }
    String kind = switch (sum) {
      case 0 -> "zero";
      case 1, 2 -> "small";
      default -> {
        yield "big";
      }
    };
    try (StringReader reader = new StringReader(kind); StringReader again = reader) {
      sum += reader.read();
    } catch (IOException | RuntimeException failure) {
      throw new IllegalStateException(failure);
    } finally {
      ticks++;
    }
    synchronized (this) {
      assert sum >= 0 : "negative";
    }
    Object boxed = sum;
    if (boxed instanceof Integer number && number > 3) {
      sum = (int) number + (sum > 1 ? 1 : 2);
    }
    Runnable anonymous = new Runnable() {
      @Override
      public void run() {
        ticks++;
      }
    };
    Function<String, Integer> parse = Integer::parseInt;
    int[][] grid = new int[2][3];
    String block = """
        text block
        """;
    return sum + this.ticks + LABEL.length() + extra.length + numbers[0] + Wide.class.hashCode();
  }

  <R> R generic(R input) {
    return input;
  }

  static int counter(final int start) {
    return start + 1;
  }

  interface Shape {
    default double area() {
      return 0;
    }
  }

  enum Mode {
    ON {
      @Override
      void run() {}
    },
    OFF;

    void run() {}
  }

  record Pair(int left, int right) {
    Pair {
      if (left > right) {
        throw new IllegalArgumentException();
      }
    }
  }
}
`;

const SOURCE_SETS: readonly (readonly [string, Readonly<Record<string, string>>])[] = [
  ['copies', { 'Adapters.java': JAVA_COPIES }],
  ['body forms', { 'Forms.java': JAVA_FORMS }],
  ['annotated varargs', { 'Urls.java': VARARGS }],
  ['every statement and expression', { 'Wide.java': WIDE }],
  [
    'two files of one package',
    {
      'p/First.java': 'package p;\nclass First { int a(int x) { return x + Second.Q; } }\n',
      'p/Second.java': 'package p;\nclass Second { static int Q = 2; int a(int x) { return x; } }',
    },
  ],
];

const FIELDS = ['file', 'name', 'start', 'end', 'tokens', 'final', 'tree'] as const;

function projected(units: readonly Readonly<Record<string, unknown>>[]) {
  return units.map((unit) => Object.fromEntries(FIELDS.map((field) => [field, unit[field]])));
}

function unitsIn(line: string): readonly Readonly<Record<string, unknown>>[] {
  return listOf(fieldOf(parseJson(line), 'nearDuplicateUnits')).map(fieldsOf);
}

function asked(root: string, names: readonly string[]) {
  return engineReuse(root, {
    files: names.map((file) => ({ file, module: '' })),
    packages: [{ root: '' }],
    exceptions: [],
    baseline: undefined,
  });
}

const engineBuilt = findEngine(process.env) !== undefined;

describe.runIf(engineBuilt)('Java units from the engine', () => {
  it.each(SOURCE_SETS)('match the web-tree-sitter units of %s', (_name, files) => {
    const root = project(files);
    const names = Object.keys(files);
    const sources = names.map((file) => ({ path: path.join(root, file), display: file }));
    const units = engineOutput(
      'java-reuse',
      { files: sources, environment: process.env, flags: [] },
      (out) => [...readEngineLinesSync(out, unitsIn)].flat(),
    );

    expect(projected(units ?? [])).toEqual(projected(readJvmUnits(root, names)));
  });
});

describe.runIf(engineBuilt)('rules over the functions of a Java file', () => {
  const body = {
    'near-duplicate': '',
    'decided-condition':
      'boolean f(int n) { if (n > 5) { return true; } if (n > 7) { return false; } return true; }',
    'duplicate-branch':
      'int f(int n, boolean a, boolean b) { if (a) { int twice = n * 2; return twice + 1; } else if (b) { int twice = n * 2; return twice + 1; } else { return n; } }',
    'integer-slip': 'boolean f(int a, int b) { return a - b > 0; }',
    'result-slip': 'boolean f(java.util.List<String> l, String s) { return l.indexOf(s) > 0; }',
    'shorter-condition': 'boolean f(boolean a, boolean b) { return a && b || a && !b; }',
  };

  it.each(Object.entries(body))('find %s', (rule, code) => {
    const file = `${JAVA_ROOT}/p/A.java`;
    const copies = `package p;\n${JAVA_COPIES}`;
    const source = rule === 'near-duplicate' ? copies : `package p;\nclass A {\n  ${code}\n}\n`;
    const found = readReusePart(project({ [file]: source }), { projects: SINGLE_PROJECT });

    expect(found.findings.map((finding) => finding.rule)).toContain(rule);
  });
});

describe('reuse with an engine that does not answer everything', () => {
  const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-java-reuse-stub-'));
  const FIRST = `${JAVA_ROOT}/p/A.java`;
  const SECOND = `${JAVA_ROOT}/p/B.java`;
  const files = {
    [FIRST]: 'package p;\n\npublic class A {\n  int get() { return 1; }\n}\n',
    [SECOND]: 'package p;\n\npublic class B {\n  int put() { return 2; }\n}\n',
  };
  const NOT_REQUIRED = '';
  const EMPTY = {
    findings: [],
    modules: [],
    imports: [],
    unread: [],
    unreadFunctions: [],
    functions: 2,
    nearDuplicateFailures: [],
    conditionFailures: [],
  };

  afterEach(() => {
    vi.unstubAllEnvs();
  });

  afterAll(() => {
    rmSync(folder, { recursive: true, force: true });
  });

  function stub(lines: readonly string[]): string {
    const binary = path.join(mkdtempSync(path.join(folder, 'engine-')), 'engine');
    writeFileSync(binary, [`#!${process.execPath}`, ...lines, ''].join('\n'));
    chmodSync(binary, 0o755);
    return binary;
  }

  function answering(lines: readonly unknown[]): string {
    const out = JSON.stringify(lines.map((line) => JSON.stringify(line)).join('\n'));
    return stub([
      'const args = process.argv.slice(2);',
      `require('node:fs').writeFileSync(args[args.indexOf('--out') + 1], ${out});`,
    ]);
  }

  function noticesOf(root: string) {
    vi.stubEnv('NITPICKER_STRUCTURE_ENGINE', NOT_REQUIRED);
    const { value, notices } = collectEngineNotices(() =>
      readReusePart(root, { projects: SINGLE_PROJECT }),
    );
    return {
      usage: value.usage,
      failures: notices
        .filter(({ step }) => step === 'java-reuse-rules')
        .map(({ failed }) => failed),
    };
  }

  it('says so and reports nothing when the engine fails', () => {
    vi.stubEnv('NITPICKER_ENGINE', stub(['process.exit(1);']));
    const { usage, failures } = noticesOf(project(files));

    expect(usage.modules).toEqual([]);
    expect(failures).toEqual([true]);
  });

  it('says so and reports nothing when the engine is off', () => {
    vi.stubEnv('NITPICKER_ENGINE', 'off');
    const { usage, failures } = noticesOf(project(files));

    expect(usage.modules).toEqual([]);
    expect(failures).toEqual([false]);
  });

  it('starts no engine without a file', () => {
    vi.stubEnv('NITPICKER_ENGINE', stub(['process.exit(1);']));
    const { value, notices } = collectEngineNotices(() => asked(project({}), []));

    expect([value?.findings, notices]).toEqual([[], []]);
  });

  it('starts no engine when the structure engine is off', () => {
    vi.stubEnv('NITPICKER_ENGINE', stub(['process.exit(1);']));
    vi.stubEnv('NITPICKER_STRUCTURE_ENGINE', 'off');
    const { notices } = collectEngineNotices(() => asked(project(files), [FIRST]));

    expect(notices.map(({ step, failed }) => [step, failed])).toEqual([
      ['java-reuse-rules', false],
    ]);
  });

  it('says so when the answer ends before the findings', () => {
    vi.stubEnv('NITPICKER_ENGINE', answering([{ command: 'java-reuse-rules' }]));
    const { value, notices } = collectEngineNotices(() => asked(project(files), [FIRST]));

    expect([value, notices.map(({ failed }) => failed)]).toEqual([undefined, [true]]);
  });

  it('names a file nobody read, and leaves out the rules that count who uses a file', () => {
    const module = { file: FIRST, role: 'production' };
    const imports = [{ from: FIRST, to: SECOND, names: [] }];
    const answer = { ...EMPTY, modules: [module], imports, unread: [SECOND] };
    vi.stubEnv('NITPICKER_ENGINE', answering([answer]));
    const { value, notices } = collectEngineNotices(() => asked(project(files), [FIRST, SECOND]));

    expect([value?.modules, value?.imports]).toEqual([[], []]);
    expect(notices.map(({ failed, reason }) => [failed, reason])).toEqual([
      [true, `the engine could not read ${SECOND}`],
    ]);
  });

  it('leaves a file the crash log already names to the report of the crash', () => {
    const log = path.join(folder, 'crashes.jsonl');
    writeFileSync(log, `${JSON.stringify({ file: SECOND })}\n`);
    vi.stubEnv('NITPICKER_ENGINE_CRASHES', log);
    const answer = {
      ...EMPTY,
      unread: [SECOND],
      unreadFunctions: [{ file: SECOND, reason: 'a panic' }],
    };
    vi.stubEnv('NITPICKER_ENGINE', answering([answer]));

    expect(collectEngineNotices(() => asked(project(files), [FIRST, SECOND])).notices).toEqual([]);
  });

  it('says what it could not check, and keeps the rest of the answer', () => {
    const module = { file: FIRST, role: 'production' };
    const last = {
      ...EMPTY,
      modules: [module],
      unreadFunctions: [{ file: SECOND, reason: 'it nests too deep' }],
      nearDuplicateFailures: ['a panic'],
      conditionFailures: ['another panic'],
    };
    vi.stubEnv(
      'NITPICKER_ENGINE',
      answering([
        { function: 3, file: FIRST, name: 'A.get()' },
        {
          condition: {
            rule: 'shorter-condition',
            unit: 3,
            line: 4,
            condition: '!!a',
            form: 'a',
            reason: 'the two mean the same',
          },
        },
        last,
      ]),
    );
    const { value, notices } = collectEngineNotices(() => asked(project(files), [FIRST, SECOND]));

    expect(value?.modules).toEqual([module]);
    expect(value?.findings.map(({ rule, path: at, symbol }) => [rule, at, symbol])).toEqual([
      ['shorter-condition', FIRST, 'A.get()'],
    ]);
    expect(notices.map(({ unchecked, reason }) => [unchecked, reason])).toEqual([
      [
        'The rules about what functions do in Java and Kotlin (near-duplicate, decided-condition, duplicate-branch, integer-slip, result-slip, shorter-condition)',
        `the engine could not read ${SECOND} (it nests too deep)`,
      ],
      [
        'The rules about conditions, branches and calculations (decided-condition, duplicate-branch, integer-slip, result-slip, shorter-condition)',
        'the engine failed: another panic',
      ],
      ['The near-duplicate check', 'the engine failed: a panic'],
    ]);
  });

  it('names a function that a rule crashed on', () => {
    const crash = { rule: 'integer-slip', unit: 0, crash: 'a panic' };
    const name = { function: 0, file: FIRST, name: 'A.get()' };
    vi.stubEnv('NITPICKER_ENGINE', answering([name, { condition: crash }, EMPTY]));
    const { value } = collectEngineNotices(() => asked(project(files), [FIRST]));

    expect(value?.findings.map(({ rule, path: at }) => [rule, at])).toEqual([
      ['rule-crashed', FIRST],
    ]);
  });

  it.each([
    ['without a function', 0, []],
    ['with functions', 2, ['near-duplicate-report']],
  ])('notes the near-duplicate engine that is off only %s', (_name, functions, steps) => {
    vi.stubEnv('NITPICKER_NEAR_DUPLICATE_ENGINE', 'off');
    vi.stubEnv('NITPICKER_ENGINE', answering([{ ...EMPTY, functions }]));
    const { notices } = collectEngineNotices(() => asked(project(files), [FIRST]));

    expect(notices.map(({ step }) => step)).toEqual(steps);
  });

  it('leaves a failure of the near-duplicate engine unsaid when it is off', () => {
    vi.stubEnv('NITPICKER_NEAR_DUPLICATE_ENGINE', 'off');
    const failed = { ...EMPTY, nearDuplicateFailures: ['a panic'] };
    vi.stubEnv('NITPICKER_ENGINE', answering([failed]));
    const { notices } = collectEngineNotices(() => asked(project(files), [FIRST]));

    expect(notices.map(({ failed: isFailure }) => isFailure)).toEqual([false]);
  });

  it.each([
    [
      'fails on its own',
      'a panic',
      () => answering([{ ...EMPTY, nearDuplicateFailures: ['a panic'] }]),
    ],
    [
      'fails with the whole call',
      'java-reuse-rules gave no answer',
      () => stub(['process.exit(1);']),
    ],
  ])('throws when the near-duplicate engine is required and %s', (_name, reason, engine) => {
    vi.stubEnv('NITPICKER_NEAR_DUPLICATE_ENGINE', 'required');
    vi.stubEnv('NITPICKER_STRUCTURE_ENGINE', NOT_REQUIRED);
    vi.stubEnv('NITPICKER_ENGINE', engine());

    expect(() => collectEngineNotices(() => asked(project(files), [FIRST]))).toThrow(
      `NITPICKER_NEAR_DUPLICATE_ENGINE=required, but ${reason}`,
    );
  });
});
