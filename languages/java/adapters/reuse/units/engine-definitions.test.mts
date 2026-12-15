import { chmodSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, afterEach, describe, expect, it, vi } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { JAVA_COPIES, JAVA_FORMS } from '../../near-duplicates/tree/test-support/java-sources.mts';
import { jvmReuseFacts } from '../jvm-reuse-facts.mts';
import type { Parsed } from '../jvm-reuse-types.mts';
import { readJvmDefinitions } from '../source/jvm-definitions.mts';
import { createReuseProjects, JAVA_ROOT, SINGLE_PROJECT } from '../test-support/reuse-projects.mts';
import { engineJavaFiles } from './engine-units.mts';

const { project } = createReuseProjects();

const MONEY = `package shop.money;

import java.util.Map;
import static shop.util.Strings.trim;
import shop.util.*;

@Deprecated
public final class Money extends Base implements Comparable<Money>, java.io.Serializable {
  public static final String CURRENCY = "EUR";
  private static final int SCALE = 2 + 1, ROUND = 4;
  private static final char SIGN = '\\u20AC';
  private static final Runnable LOG = () -> { System.out.println(); };
  static final int[] STEPS = {1, 2};
  private final long cents;
  static { System.out.println("loaded"); }
  { System.out.println("instance"); }
  public Money(long cents) { this.cents = cents; }
  public static Money of(@Size(max = 3) final long cents) { return new Money(cents); }
  public static Money of(int cents) { return new Money(cents); }
  public static <T extends Number> Money of(Map<String, T> parts, int... more) { return null; }
  private static String format(Map<String, Integer> totals) { return totals + CURRENCY; }
  public long cents() { return cents; }
  public static void main(String[] args) {}
}

interface Pricing { int LIMIT = 5; static int twice(int x) { return x * 2; } int price();
  default int zero() { return 0; } }
enum Color { RED, GREEN { void paint() {} }; static Color parse(String s) { return RED; } }
record Point(int x, int y) { static Point origin() { return new Point(0, 0); } Point {} }
@interface Marker { String value() default "m"; }
non-sealed abstract class Shape permits Circle { static final String NAME = """
    shape "of" text
    """; }
`;

const ENTRIES = `package shop.plugins;

/* a comment with "quotes" and 'ticks' */
@AutoService(Processor.class)
public class Größe {
  // a line comment with { braces }
  public static final double RATE = 1.5e3;
  static int count() { return Größe.class.hashCode(); }
}

@Mojo(name = "go") final class Goal {}
class Plain { static int open = "unclosed
; }
`;

const SOURCE_SETS: readonly (readonly [string, Readonly<Record<string, string>>])[] = [
  ['copies', { 'Adapters.java': JAVA_COPIES }],
  ['body forms', { 'Forms.java': JAVA_FORMS }],
  ['every kind of member', { 'Money.java': MONEY }],
  ['entry points, comments and literals', { 'Entries.java': ENTRIES }],
  ['an empty file', { 'Empty.java': '' }],
];

/** A `Parsed` value as JSON carries it: the sets as lists, the undefined fields dropped. */
function written(parsed: Parsed | undefined): unknown {
  if (parsed === undefined) {
    return undefined;
  }
  const { declaredTypes, memberNames } = parsed;
  const listed = { ...parsed, declaredTypes: [...declaredTypes], memberNames: [...memberNames] };
  const value: unknown = JSON.parse(JSON.stringify(listed));
  return value;
}

function scanned(root: string, file: string): unknown {
  return written(readJvmDefinitions(readFileSync(path.join(root, file), 'utf8')));
}

const engineBuilt = findEngine(process.env) !== undefined;

describe.runIf(engineBuilt)('Java definitions from the engine', () => {
  it.each(SOURCE_SETS)('match the TypeScript scanner on %s', (_name, files) => {
    const root = project(files);
    const names = Object.keys(files);
    const fromEngine = engineJavaFiles(root, names);
    const engineParsed = names.map((file) => written(fromEngine?.get(file)?.parsed));

    expect(engineParsed).toEqual(names.map((file) => scanned(root, file)));
  });
});

describe('Java definitions from an engine line', () => {
  const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-java-definitions-stub-'));
  const file = `${JAVA_ROOT}/p/A.java`;
  const handedBack = `${JAVA_ROOT}/p/B.java`;
  const name = 'FromEngine';
  const tokens = [
    { text: 'class', kind: 'identifier', line: 1 },
    { text: name, kind: 'identifier', line: 1 },
    { text: '{', kind: 'operator', line: 1 },
    { text: '}', kind: 'operator', line: 1 },
  ];
  const texts = tokens.map(({ text }) => text);
  const definition = {
    name,
    kind: 'class',
    line: 1,
    lines: 1,
    exported: true,
    exportNames: [name],
    tokens: texts,
    text: texts.join(' '),
    usedLocally: false,
    start: 0,
    end: texts.length,
  };
  const parsed = {
    packageName: 'p',
    imports: [{ path: 'java.util.List', wildcard: false, static: false }],
    tokens,
    headerEnd: 0,
    definitions: [definition],
  };
  const lines = [
    { schemaVersion: 1, engine: 'stub', command: 'java-reuse' },
    { path: file, nearDuplicateUnits: [], ...parsed, declaredTypes: [name], memberNames: [name] },
    { path: handedBack, handBack: 'unparsed' },
  ];

  afterEach(() => {
    vi.unstubAllEnvs();
  });

  afterAll(() => {
    rmSync(folder, { recursive: true, force: true });
  });

  function stubEngine(): string {
    const binary = path.join(mkdtempSync(path.join(folder, 'engine-')), 'engine');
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

  const files = {
    [file]: 'package p;\n\npublic class A {\n  static int get() { return 1; }\n}\n',
    [handedBack]: 'package p;\n\npublic class B {}\n',
  };

  it('reads the definitions and imports of each file line, and skips the other lines', () => {
    const root = project(files);
    vi.stubEnv('NITPICKER_ENGINE', stubEngine());

    const read = engineJavaFiles(root, Object.keys(files));

    expect([...(read?.keys() ?? [])]).toEqual([file]);
    expect(read?.get(file)).toEqual({
      units: [],
      parsed: { ...parsed, declaredTypes: new Set([name]), memberNames: new Set([name]) },
    });
  });

  it('takes the engine definitions, and the TypeScript scanner for a file it hands back', () => {
    const root = project(files);
    vi.stubEnv('NITPICKER_ENGINE', stubEngine());

    const facts = jvmReuseFacts(root, {
      projects: SINGLE_PROJECT,
      exclude: [],
      analyzeGeneratedSources: false,
    });

    const found = facts.definitions.map(
      (definition) => `${definition.file} ${String(definition['name'])}`,
    );
    expect(found.toSorted((left, right) => left.localeCompare(right))).toEqual([
      `${file} ${name}`,
      `${handedBack} B`,
    ]);
  });
});
