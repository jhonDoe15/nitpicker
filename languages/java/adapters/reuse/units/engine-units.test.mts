import { chmodSync, existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, afterEach, describe, expect, it, vi } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { fieldOf, textOf } from '../../../../../shared/values/readers.mts';
import { readJvmUnits } from '../../near-duplicates/jvm-trees.mts';
import { JAVA_COPIES, JAVA_FORMS } from '../../near-duplicates/tree/test-support/java-sources.mts';
import { jvmReuseFacts } from '../jvm-reuse-facts.mts';
import { createReuseProjects, JAVA_ROOT, SINGLE_PROJECT } from '../test-support/reuse-projects.mts';
import { engineJavaFiles } from './engine-units.mts';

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

const engineBuilt = findEngine(process.env) !== undefined;

describe.runIf(engineBuilt)('Java units from the engine', () => {
  it.each(SOURCE_SETS)('match the web-tree-sitter units of %s', (_name, files) => {
    const root = project(files);
    const names = Object.keys(files);
    const fromEngine = engineJavaFiles(root, names);

    expect(fromEngine).toBeInstanceOf(Map);
    const units = names.flatMap((file) => fromEngine?.get(file)?.units ?? []);
    expect(projected(units)).toEqual(projected(readJvmUnits(root, names)));
  });
});

describe('Java units without a working engine', () => {
  const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-java-units-stub-'));
  const marker = path.join(folder, 'called');
  const files = {
    [`${JAVA_ROOT}/p/A.java`]: 'package p;\n\npublic class A {\n  int get() { return 1; }\n}\n',
    [`${JAVA_ROOT}/p/B.java`]: 'package p;\n\npublic class B {\n  int put() { return 2; }\n}\n',
  };
  const NAMES = ['A.get()', 'B.put()'];
  const STRUCTURE_SWITCH = 'NITPICKER_STRUCTURE_ENGINE';
  const NOT_REQUIRED_SO_FALLBACK_ALLOWED = '';
  const NO_DEFINITIONS = {
    packageName: 'p',
    imports: [],
    tokens: [],
    headerEnd: 0,
    declaredTypes: [],
    memberNames: [],
    definitions: [],
  };

  afterEach(() => {
    vi.unstubAllEnvs();
    rmSync(marker, { force: true });
  });

  afterAll(() => {
    rmSync(folder, { recursive: true, force: true });
  });

  function failingEngine(): string {
    const binary = path.join(mkdtempSync(path.join(folder, 'engine-')), 'engine');
    writeFileSync(
      binary,
      [
        `#!${process.execPath}`,
        `require('node:fs').writeFileSync(${JSON.stringify(marker)}, 'called');`,
        'process.exit(1);',
        '',
      ].join('\n'),
    );
    chmodSync(binary, 0o755);
    return binary;
  }

  /** An engine that writes a header, the units of the first file and a hand-back for the second. */
  function answeringEngine(units: readonly Readonly<Record<string, unknown>>[]): string {
    const binary = path.join(mkdtempSync(path.join(folder, 'engine-')), 'engine');
    const [first = '', second = ''] = Object.keys(files);
    const lines = [
      { schemaVersion: 1, engine: 'stub', command: 'java-reuse' },
      { path: first, nearDuplicateUnits: units, ...NO_DEFINITIONS },
      { path: second, handBack: 'unparsed' },
    ];
    const out = JSON.stringify(lines.map((line) => JSON.stringify(line)).join('\n'));
    writeFileSync(
      binary,
      [
        `#!${process.execPath}`,
        'const args = process.argv.slice(2);',
        `require('node:fs').writeFileSync(args[args.indexOf('--out') + 1], ${out});`,
        '',
      ].join('\n'),
    );
    chmodSync(binary, 0o755);
    return binary;
  }

  function unitNames(root: string): string[] {
    const facts = jvmReuseFacts(root, {
      projects: SINGLE_PROJECT,
      exclude: [],
      analyzeGeneratedSources: false,
    });
    return facts.nearDuplicateUnits
      .map((unit) => textOf(fieldOf(unit, 'name')))
      .toSorted((left, right) => left.localeCompare(right));
  }

  it('reads the units with web-tree-sitter when the engine fails', () => {
    const root = project(files);
    vi.stubEnv('NITPICKER_ENGINE', failingEngine());
    vi.stubEnv(STRUCTURE_SWITCH, NOT_REQUIRED_SO_FALLBACK_ALLOWED);

    expect(engineJavaFiles(root, Object.keys(files))).toBeUndefined();
    expect(existsSync(marker)).toBe(true);
    expect(unitNames(root)).toEqual(NAMES);
  });

  it('makes no engine call when the engine is off', () => {
    const root = project(files);
    vi.stubEnv('NITPICKER_ENGINE', 'off');
    vi.stubEnv(STRUCTURE_SWITCH, NOT_REQUIRED_SO_FALLBACK_ALLOWED);

    expect(engineJavaFiles(root, Object.keys(files))).toBeUndefined();
    expect(unitNames(root)).toEqual(NAMES);
  });

  it('makes no engine call when the structure engine is off', () => {
    const root = project(files);
    vi.stubEnv('NITPICKER_ENGINE', failingEngine());
    vi.stubEnv(STRUCTURE_SWITCH, 'off');

    expect(engineJavaFiles(root, Object.keys(files))).toBeUndefined();
    expect(existsSync(marker)).toBe(false);
    expect(unitNames(root)).toEqual(NAMES);
  });

  it("takes the engine's units, and web-tree-sitter for a file it hands back", () => {
    const root = project(files);
    const [first = ''] = Object.keys(files);
    const unit = { file: first, name: 'FromEngine', start: 1, end: 1, tokens: 1, final: false };
    vi.stubEnv('NITPICKER_ENGINE', answeringEngine([unit]));

    expect(engineJavaFiles(root, Object.keys(files))?.get(first)?.units).toEqual([unit]);
    expect(unitNames(root)).toEqual([NAMES[1], 'FromEngine']);
  });
});
