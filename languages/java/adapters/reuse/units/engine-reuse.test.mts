import { chmodSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, afterEach, describe, expect, it, vi } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { collectEngineNotices } from '../../../../../shared/engine/notices/notice-scope.mts';
import { readJvmUnits } from '../../near-duplicates/jvm-trees.mts';
import { JAVA_COPIES, JAVA_FORMS } from '../../near-duplicates/tree/test-support/java-sources.mts';
import { readReusePart } from '../jvm-reuse-facts.mts';
import { createReuseProjects, JAVA_ROOT, SINGLE_PROJECT } from '../test-support/reuse-projects.mts';
import { engineReuse } from './engine-reuse.mts';
import { javaUnitFacts } from './java-units.mts';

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
    const units = asked(root, names)?.units;

    expect(projected(names.flatMap((file) => units?.get(file) ?? []))).toEqual(
      projected(readJvmUnits(root, names)),
    );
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
    const answer = { findings: [], modules: [module], imports, testCode: [], unread: [SECOND] };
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
    const answer = { findings: [], modules: [], imports: [], testCode: [], unread: [SECOND] };
    vi.stubEnv('NITPICKER_ENGINE', answering([answer]));

    expect(collectEngineNotices(() => asked(project(files), [FIRST, SECOND])).notices).toEqual([]);
  });

  it("takes the engine's units, and web-tree-sitter for a file it hands back", () => {
    const root = project(files);
    const unit = { file: FIRST, name: 'FromEngine', start: 1, end: 1, tokens: 1, final: false };
    const testCode = [SECOND];
    vi.stubEnv(
      'NITPICKER_ENGINE',
      answering([
        { schemaVersion: 1, engine: 'stub', command: 'java-reuse-rules' },
        { findings: [], modules: [], imports: [], testCode, unread: [] },
        { path: FIRST, nearDuplicateUnits: [unit] },
        { handBack: { file: SECOND, reason: 'unparsed' } },
      ]),
    );
    const units = asked(root, [FIRST, SECOND])?.units ?? new Map();

    expect(
      javaUnitFacts(root, [FIRST, SECOND], { units, testCode }).map((found) => [
        found['name'],
        found['test'],
      ]),
    ).toEqual([
      ['FromEngine', undefined],
      ['B.put()', true],
    ]);
  });
});
