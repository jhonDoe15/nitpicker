import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../../../core/diff/git/test-support/git-repository.mts';
import { readModuleFindings } from '../../../builds/java-modules.mts';
import { findingsOf } from '../../typed/java-values.mts';
import { readingFrom, reportBaseOf, writeModules } from '../../test-support/report-base.mts';
import { readJavaFindings } from '../java-reports.mts';
import { lazyStartupFacts } from './startup-only.mts';
import { withoutStartupOnlyState } from './startup-state.mts';

/**
 * Shapes a reviewer showed the startup fact once wrongly dropped: each finding must stay.
 * Fixture files are Java under `src/main/java/quokka` unless their name holds a folder.
 */
const { temporaryRoot } = useGitFixtures();
const MAIN = 'src/main/java';
const KINDS = {
  write: ['spotbugs', 'ST_WRITE_TO_STATIC_FROM_INSTANCE_METHOD'],
  collection: ['pmd', 'MutableStaticCollection'],
} as const;
type Probe = readonly [keyof typeof KINDS, string, string];
type Files = Readonly<Record<string, string>>;
const IMPORTS = 'import java.util.*;\n';
const BEAN = '@org.springframework.stereotype.Component\n';
const HOOK = '@javax.annotation.PostConstruct';

function pathOf(file: string): string {
  return file.includes('/') ? file : `${MAIN}/quokka/${file}`;
}

function lineOf(text: string, marker: string): number {
  const line = text.split('\n').findIndex((each) => each.includes(marker)) + 1;
  if (line === 0) {
    throw new Error(`no ${marker} in the fixture`);
  }
  return line;
}

function markers(probes: readonly Probe[]): string[] {
  return probes.map(([, , marker]) => marker);
}

/** The markers of the probes the filter keeps, reading every root that holds a fixture. */
function kept(files: Files, probes: readonly Probe[]): string[] {
  const root = temporaryRoot('startup-reported-');
  writeFiles(root, Object.fromEntries(Object.entries(files).map(([f, t]) => [pathOf(f), t])));
  const findings = probes.map(([kind, file, marker]) => {
    const [tool, rule] = KINDS[kind];
    const line = lineOf(files[file] ?? '', marker);
    return { tool, rule, path: pathOf(file), location: { line }, marker };
  });
  const sourceRoots = [MAIN, 'src/main/kotlin'];
  return withoutStartupOnlyState(
    findings,
    lazyStartupFacts({ projectRoot: root, sourceRoots }),
  ).map((finding) => (finding as { marker: string }).marker);
}

/** A collection finding on the declaration of each named field of a file. */
function fields(file: string, names: readonly string[]): Probe[] {
  return names.map((name) => ['collection', file, ` ${name} = `]);
}

describe('start hooks the fact does not trust', () => {
  it('keeps writes in Spring runners, which run after the server accepts requests', () => {
    const files = {
      'Hopper.java': `package quokka;
${IMPORTS}${BEAN}public class Hopper implements org.springframework.boot.CommandLineRunner {
  private static final Map<String, String> GLYPHS = new HashMap<>();
  static String gear;
  @Override public void run(String... args) {
    GLYPHS.putAll(Map.of());
    gear = "x";
  }
  public static String name(String key) { return GLYPHS.get(key); }
}
`,
      'Acorn.java': `package quokka;
${BEAN}public class Acorn implements org.springframework.boot.ApplicationRunner {
  static String pennant;
  @Override public void run(org.springframework.boot.ApplicationArguments args) {
    pennant = "poised";
  }
}
`,
    };
    const probes: Probe[] = [
      ['collection', 'Hopper.java', 'Map<String, String> GLYPHS'],
      ['write', 'Hopper.java', 'gear = "x"'],
      ['write', 'Acorn.java', 'pennant = "poised"'],
    ];

    expect(kept(files, probes)).toEqual(markers(probes));
  });

  it('reads a scope written before an annotation with an array argument', () => {
    const files = {
      'Moth.java': `package quokka;
@org.springframework.context.annotation.Scope("prototype") @SuppressWarnings({"unused"})
${BEAN}public class Moth { static int hatched; ${HOOK} void tuneUp() {
    hatched = hatched + 1;
  }
}
`,
    };
    const probes: Probe[] = [['write', 'Moth.java', 'hatched = hatched + 1']];

    expect(kept(files, probes)).toEqual(markers(probes));
  });

  it('counts a Kotlin caller of a hook and a method reference to one', () => {
    const files = {
      'Almanac.java': `package quokka;
${IMPORTS}@org.springframework.stereotype.Service
public class Almanac {
  private static final Map<String, String> ENTRIES = new HashMap<>();
  static String editio;
  ${HOOK} public void rewhirlEntries() {
    ENTRIES.clear();
    editio = "v";
  }
  public static String rule(String key) { return ENTRIES.get(key); }
}
`,
      'src/main/kotlin/quokka/Steward.kt':
        'package quokka\nclass Steward(val a: Almanac) { fun tend() { a.rewhirlEntries() } }\n',
      'Chime.java': `package quokka;
${BEAN}public class Chime { static long rung; ${HOOK} public void chirp() {
    rung = 1;
  }
}
`,
      'Sundial.java':
        'package quokka;\nclass Sundial { Runnable tock(Chime p) { return p::chirp; } }\n',
    };
    const probes: Probe[] = [
      ['collection', 'Almanac.java', 'Map<String, String> ENTRIES'],
      ['write', 'Almanac.java', 'editio = "v"'],
      ['write', 'Chime.java', 'rung = 1'],
    ];

    expect(kept(files, probes)).toEqual(markers(probes));
  });

  it('keeps an overriding hook and every hook of a class that lets this escape', () => {
    const files = {
      'Tumbler.java': `package quokka;
${IMPORTS}import java.util.concurrent.*;
${BEAN}public class Tumbler implements Runnable {
  private static final Map<String, String> HEAP = new HashMap<>();
  private static long filledAt;
  private ScheduledExecutorService oven;
  ${HOOK} @Override public void run() {
    HEAP.clear();
    filledAt = System.nanoTime();
  }
  ${HOOK} void plan() {
    oven.scheduleAtFixedRate(this, 1, 1, TimeUnit.MINUTES);
  }
  public static String find(String key) { return HEAP.get(key); }
}
`,
      'Lark.java': `package quokka;
${BEAN}public class Lark { static int spotted; ${HOOK} void poised() {
    spotted = 1;
  }
  void share(java.util.List<Object> all) { all.add(this); }
}
`,
    };
    const probes: Probe[] = [
      ['collection', 'Tumbler.java', 'Map<String, String> HEAP'],
      ['write', 'Tumbler.java', 'filledAt = System.nanoTime()'],
      ['write', 'Lark.java', 'spotted = 1'],
    ];

    expect(kept(files, probes)).toEqual(markers(probes));
  });

  it('keeps every Play start job, which may schedule itself again', () => {
    const job = (name: string, body: string): string => `package quokka;
@play.jobs.OnApplicationStart
public class ${name} extends play.jobs.Job {
  static String gear;
  @Override public void doJob() {
    gear = String.valueOf(System.nanoTime());
    ${body}
  }
}
`;
    const files = { 'Kettle.java': job('Kettle', 'in(30);'), 'Tandemo.java': job('Tandemo', '') };
    const probes = ['Kettle', 'Tandemo'].map((name): Probe => [
      'write',
      `${name}.java`,
      'gear = String',
    ]);

    expect(kept(files, probes)).toEqual(markers(probes));
  });

  it('keeps a hook that may hand work to another thread, each way on its own', () => {
    const handOffs: Readonly<Record<string, string>> = {
      Spool: 'new Thread(Spool::whirl).start();',
      Reel: 'Runnable r = Reel::whirl;',
      Wisp: 'Runnable r = () -> whirl();',
      Gyre: 'Object o = new Object() { };',
      Ratchet: 'spinner.start();',
      Ferry: 'oven.submit(chore);',
      Barge: 'oven.execute(chore);',
      Skiff: 'oven.scheduleWithFixedDelay(chore, 1, 1, null);',
      Calm: 'int k = 2;',
    };
    const files = Object.fromEntries(
      Object.entries(handOffs).map(([name, statement]) => [
        `${name}.java`,
        `package quokka;
${BEAN}public class ${name} {
  static long tally; Thread spinner; Runnable chore;
  java.util.concurrent.ScheduledExecutorService oven;
  ${HOOK} void go() {
    ${statement}
    tally = 1;
  }
  static void whirl() { System.out.println(tally); }
}
`,
      ]),
    );
    const probes = Object.keys(handOffs).map((name): Probe => [
      'write',
      `${name}.java`,
      'tally = 1',
    ]);

    expect(kept(files, probes)).toEqual(markers(probes.filter(([, file]) => file !== 'Calm.java')));
  });
});

describe('static collections the fact does not trust', () => {
  it('keeps a collection not declared alone and built by a plain JDK constructor', () => {
    const files = {
      'Attic.java': `package quokka;
${IMPORTS}public class Attic {
  private static final Map<String, String> RECENT = new LinkedHashMap<>(16, 0.75f, true);
  private static final Map<String, String> FLIMSY = new WeakHashMap<>();
  private static final Map<String, String> MADE = baked();
  private static final Map<String, String> OWN = new Loft<>();
  private static final Map<String, String> SHARED = Depot.shared();
  private static final Map<String, String> BARE = new HashMap<>(16);
  private static final List<String> CLONED = new ArrayList<>(List.of("a", "b"));
  private static final List<String> A = new ArrayList<>(), B = new ArrayList<>();
  private static final Map<String, String> BRACED = new HashMap<>() {{ put("g", "7"); }};
  static final Map<String, String> LOOSE = new HashMap<>();
  static {
    A.add("a"); B.add("b"); CLONED.add("c");
    RECENT.put("a", "1"); FLIMSY.put("b", "2"); MADE.put("c", "3"); OWN.put("d", "4");
    SHARED.put("e", "5"); BARE.put("f", "6");
    LOOSE.put("i", "9"); BRACED.put("j", "10");
  }
  private static Map<String, String> baked() { return new LinkedHashMap<>(16, 0.75f, true); }
  public static boolean has(String s) { return B.contains(s) || CLONED.contains(s); }
  public static String find(String k) {
    return RECENT.get(k) + FLIMSY.get(k) + MADE.get(k) + OWN.get(k) + SHARED.get(k) + BARE.get(k)
      + BRACED.get(k) + LOOSE.get(k);
  }
}
class Loft<K, V> extends LinkedHashMap<K, V> { Loft() { super(16, 0.75f, true); } }
`,
    };
    const probes: Probe[] = [
      ...fields('Attic.java', ['RECENT', 'FLIMSY', 'MADE', 'OWN', 'SHARED', 'BRACED', 'LOOSE']),
      ['collection', 'Attic.java', 'B = new ArrayList'],
    ];

    const plain = fields('Attic.java', ['BARE', 'CLONED']);

    expect(kept(files, [...probes, ...plain])).toEqual(markers(probes));
  });

  it('keeps a collection Lombok may expose through generated accessors', () => {
    const files = {
      'Cellar.java': `package quokka;
${IMPORTS}public class Cellar {
  @lombok.Getter private static final Map<String, String> VAULT = new HashMap<>();
  static { VAULT.put("a", "b"); }
  public static String find(String k) { return VAULT.get(k); }
}
`,
      'Larder.java': `package quokka;
${IMPORTS}import lombok.*;
@Getter
public class Larder {
  private static final Map<String, String> CRATE = new HashMap<>();
  static { CRATE.put("a", "b"); }
  public static String find(String k) { return CRATE.get(k); }
}
`,
    };
    const probes = [...fields('Cellar.java', ['VAULT']), ...fields('Larder.java', ['CRATE'])];

    expect(kept(files, probes)).toEqual(markers(probes));
  });

  it('keeps elements handed out unless every element type is immutable', () => {
    const files = {
      'Bins.java': `package quokka;
${IMPORTS}public class Bins {
  enum Hue { AMBER, TEAL }
  private static final Map<String, List<String>> BY_TAG = new HashMap<>();
  private static final Map<String, List<String>> ALIASED = new HashMap<>();
  private static final Map<String, List<String>> GIVEN = new HashMap<>();
  private static final Map<String, Object> COERCED = new HashMap<>();
  private static final List<StringBuilder> BUFS = new ArrayList<>();
  private static final List<List<String>> LISTS = new ArrayList<>();
  private static final List RAW = new ArrayList();
  private static final List<? extends CharSequence> WILD = new ArrayList<>();
  private static final List<List<String>> EACH = new ArrayList<>();
  private static final Map<String, String> ROOTS = new HashMap<>(); private static Set<String> PEEK;
  private static final Map<String, Hue> HUES = new HashMap<>();
  private static final Set<String> MOTTOS = new HashSet<>();
  private static final List<StringBuilder> SIZED = new ArrayList<>();
  static {
    BY_TAG.put("a", new ArrayList<>()); ALIASED.put("a", new ArrayList<>());
    GIVEN.put("a", new ArrayList<>()); COERCED.put("a", new ArrayList<String>());
    BUFS.add(new StringBuilder()); LISTS.add(new ArrayList<>()); RAW.add("r"); WILD.size();
    EACH.add(new ArrayList<>()); HUES.put("a", Hue.AMBER); MOTTOS.add("t");
    SIZED.add(new StringBuilder()); ROOTS.put("r", "s"); PEEK = ROOTS.keySet();
  }
  public static void add(String k, String v) { BY_TAG.get(k).add(v); }
  public static void nickname(String k, String v) { List<String> l = ALIASED.get(k); l.add(v); }
  public static List<String> of(String k) { return GIVEN.get(k); }
  public static void recast(String v) { ((List<String>) COERCED.get("a")).add(v); }
  public static void log(String s) { BUFS.forEach(b -> b.append(s)); }
  public static void put(String v) { LISTS.stream().forEach(l -> l.add(v)); }
  public static Object raw() { return RAW.get(0) + "" + WILD.get(0); }
  public static void each(String v) { for (List<String> l : EACH) { l.add(v); } }
  public static void prune(String k) { PEEK.remove(k); ROOTS.size(); }
  public static Hue hue(String k) { return HUES.get(k); }
  public static String all() {
    StringBuilder out = new StringBuilder();
    for (String t : MOTTOS) { out.append(t); }
    MOTTOS.forEach(out::append);
    return out + String.valueOf(SIZED.size()) + SIZED.isEmpty() + MOTTOS.stream().count();
  }
}
`,
    };
    const probes = [
      ...fields('Bins.java', ['BY_TAG', 'ALIASED', 'GIVEN', 'COERCED', 'BUFS', 'LISTS']),
      ...fields('Bins.java', ['RAW', 'WILD', 'EACH', 'ROOTS']),
    ];
    const dropped = fields('Bins.java', ['HUES', 'MOTTOS', 'SIZED']);

    expect(kept(files, [...probes, ...dropped])).toEqual(markers(probes));
  });
});

/** The report files a module needs besides its PMD results, by name. */
function quietReports(pmd: readonly object[]): Files {
  const sarif = (name: string, results: readonly object[]) =>
    JSON.stringify({ runs: [{ tool: { driver: { name, rules: [] } }, results }] });
  return {
    'pmd.sarif': sarif('PMD', pmd),
    'spotbugs.sarif': sarif('SpotBugs', []),
    'errorprone.json': '[]',
    'jacoco.xml': '<report name="quokka"></report>',
    'format.txt': '',
    'checkstyle.xml': '<checkstyle></checkstyle>',
    'structure.json': '[]',
    'classes.json': JSON.stringify({ files: {}, classes: [] }),
    'duplicates.json': JSON.stringify({ runs: [] }),
  };
}

/** A PMD MutableStaticCollection result on the line of a file that holds the marker. */
function collectionResult(file: string, text: string, marker: string): object {
  const region = { startLine: lineOf(text, marker) };
  return {
    ruleId: 'MutableStaticCollection',
    message: { text: 'static collection' },
    locations: [{ physicalLocation: { artifactLocation: { uri: `file://${file}` }, region } }],
  };
}

function collectionLines(findings: unknown): string[] {
  return findingsOf(findings)
    .filter(({ rule }) => rule === 'MutableStaticCollection')
    .map(({ path: file, location }) => `${file}:${String(location?.line)}`);
}

describe('the report pipeline', () => {
  const ALMANAC = `package quokka;
${IMPORTS}@org.springframework.stereotype.Service
public class Almanac {
  private static final Map<String, String> ENTRIES = new HashMap<>();
  private static final Set<String> BARRED = new HashSet<>();
  static { BARRED.add("a"); }
  ${HOOK} public void rewhirlEntries() {
    ENTRIES.put("k", "v");
  }
  public static boolean barred(String k) { return BARRED.contains(k) || ENTRIES.containsKey(k); }
}
`;
  const ENTRIES_LINE = lineOf(ALMANAC, 'Map<String, String> ENTRIES');

  /** The collection findings of a one-module project, with or without a Kotlin caller. */
  function reported(kotlin: string | undefined): string[] {
    const root = temporaryRoot('startup-pipeline-');
    const reports = writeModules(root);
    const java = `${MAIN}/quokka/Almanac.java`;
    writeFiles(root, {
      [java]: ALMANAC,
      ...(kotlin === undefined ? {} : { 'src/main/kotlin/quokka/Steward.kt': kotlin }),
    });
    const results = ['Map<String, String> ENTRIES', 'Set<String> BARRED'].map((marker) =>
      collectionResult(path.join(root, java), ALMANAC, marker),
    );
    writeFiles(reports, {
      ...quietReports(results),
      'manifest.json': JSON.stringify({
        sourceRoots: [MAIN],
        kotlinSourceRoots: ['src/main/kotlin'],
      }),
    });
    writeFiles(reportBaseOf(root), { 'duplicates.json': JSON.stringify({ runs: [] }) });
    return collectionLines(readingFrom(readJavaFindings)(root, { quick: true }).findings);
  }

  /** The collection findings of a Maven reactor whose `web` module may reach the hook. */
  function reactor(web: string, options: Readonly<Record<string, unknown>> = {}): string[] {
    const root = temporaryRoot('startup-reactor-');
    const java = `core/${MAIN}/quokka/Almanac.java`;
    writeFiles(root, {
      [java]: ALMANAC,
      [`web/${MAIN}/quokka/Porter.java`]: web,
      'target/nitpicker/duplicates.json': JSON.stringify({ runs: [] }),
    });
    const manifest = JSON.stringify({ build: 'maven', sourceRoots: [MAIN], testSourceRoots: [] });
    const result = collectionResult(path.join(root, java), ALMANAC, 'Map<String, String> ENTRIES');
    for (const [module, pmd] of [
      ['core', [result]],
      ['web', []],
    ] as const) {
      writeFiles(path.join(root, module, 'target/nitpicker'), {
        ...quietReports(pmd),
        'manifest.json': manifest,
        'jdeps.txt': '',
        'jdeps-classes.txt': '',
      });
    }
    const modules = ['core', 'web'].map((module) => path.join(root, module));
    if (options['alone'] === true) {
      const reportRoot = path.join(root, 'core/target/nitpicker');
      const module = {
        key: 'root',
        path: ':',
        dir: '',
        reportRoot,
        manifest: JSON.parse(manifest),
      };
      const report = { modules: [module], manifest: module.manifest };
      const core = readJavaFindings(path.join(root, 'core'), {
        quick: true,
        reactorRoot: root,
        modulePath: 'core',
        projectWide: false,
        reportBase: reportRoot,
        report,
      });
      return collectionLines(core.findings);
    }
    return collectionLines(
      readModuleFindings(root, modules, { reportDirectory: 'target/nitpicker', quick: true }),
    );
  }

  it('drops startup-only collections and reads the Kotlin roots of the manifest', () => {
    const caller =
      'package quokka\nclass Steward(val a: Almanac) { fun h() = a.rewhirlEntries() }\n';

    expect(reported(undefined)).toEqual([]);
    expect(reported(caller)).toEqual([`${MAIN}/quokka/Almanac.java:${String(ENTRIES_LINE)}`]);
  });

  it('reads every module of a Maven reactor, and drops nothing for a module read alone', () => {
    const quiet = 'package quokka;\nclass Porter { }\n';
    const calls = 'package quokka;\nclass Porter { void h(Almanac a) { a.rewhirlEntries(); } }\n';
    const builds = 'package quokka;\nclass Porter { Object o = new Almanac(); }\n';
    const finding = `core/${MAIN}/quokka/Almanac.java:${String(ENTRIES_LINE)}`;

    expect(reactor(quiet)).toEqual([]);
    expect(reactor(calls)).toEqual([finding]);
    expect(reactor(builds)).toEqual([finding]);
    expect(reactor(quiet, { alone: true })).toEqual([
      `${MAIN}/quokka/Almanac.java:${String(ENTRIES_LINE)}`,
    ]);
  });
});
