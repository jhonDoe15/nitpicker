import { describe, expect, it } from 'vitest';
import { fieldOf, textOf } from '../../../../../shared/values/readers.mts';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../../../core/diff/git/test-support/git-repository.mts';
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
/** A finding's kind, file and the marker on its line, with its column when it has one. */
type Probe = readonly [keyof typeof KINDS, string, string, number?];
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
  const findings = probes.map(([kind, file, marker, column]) => {
    const [tool, rule] = KINDS[kind];
    const line = lineOf(files[file] ?? '', marker);
    return { tool, rule, path: pathOf(file), location: { line, column }, marker };
  });
  const sourceRoots = [MAIN, 'src/main/kotlin'];
  return withoutStartupOnlyState(
    findings,
    lazyStartupFacts({ projectRoot: root, sourceRoots }),
  ).map((finding) => textOf(fieldOf(finding, 'marker')));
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

  it('counts a Kotlin caller of a hook and a method or constructor reference to one', () => {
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
      'Bellows.java': `package quokka;
${BEAN}public class Bellows { static long puffed; ${HOOK} public void huff() {
    puffed = 1;
  }
}
`,
      'Forge.java':
        'package quokka;\nclass Forge { java.util.function.Supplier<Bellows> s = Bellows::new; }\n',
    };
    const probes: Probe[] = [
      ['collection', 'Almanac.java', 'Map<String, String> ENTRIES'],
      ['write', 'Almanac.java', 'editio = "v"'],
      ['write', 'Chime.java', 'rung = 1'],
      ['write', 'Bellows.java', 'puffed = 1'],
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

  it('keeps a Play start job that schedules itself again, and no other', () => {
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
    const probes: Probe[] = [
      ['write', 'Kettle.java', 'gear = String'],
      ['write', 'Tandemo.java', 'gear = String'],
    ];

    expect(kept(files, probes)).toEqual(markers(probes.slice(0, 1)));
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
      Bobbin: 'java.util.concurrent.CompletableFuture.runAsync(chore);',
      Spindle: 'java.util.concurrent.CompletableFuture.supplyAsync(brewer);',
      Loom: 'forks.invoke(job);',
      Shuttle: 'oven.invokeAll(pleas);',
      Treadle: 'oven.invokeAny(pleas);',
      Distaff: 'job.fork();',
      Heddle: 'chores.parallelStream().count();',
      Warp: 'chores.stream().parallel().count();',
      Weft: 'spinner = new Thread(chore);',
      Selvage: 'new java.util.Timer().purge();',
      Calm: 'int k = 2;',
    };
    const files = Object.fromEntries(
      Object.entries(handOffs).map(([name, statement]) => [
        `${name}.java`,
        `package quokka;
${BEAN}public class ${name} {
  static long tally; Thread spinner; Runnable chore; java.util.List<Runnable> chores;
  java.util.concurrent.ScheduledExecutorService oven; java.util.concurrent.ForkJoinPool forks;
  java.util.concurrent.RecursiveAction job; java.util.function.Supplier<Long> brewer;
  java.util.List<java.util.concurrent.Callable<Long>> pleas;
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

  it('keeps a hook whose class another class names by a class literal', () => {
    const files = {
      'Grotto.java': `package quokka;
${BEAN}public class Grotto { static String mood; ${HOOK} public void wake() {
    mood = String.valueOf(System.nanoTime());
  }
}
`,
      'Kiln.java': `package quokka;
${BEAN}public class Kiln {
  Object stoke(org.springframework.beans.factory.config.AutowireCapableBeanFactory f) {
    return f.createBean(Grotto.class);
  }
}
`,
    };
    const probes: Probe[] = [['write', 'Grotto.java', 'mood = String']];

    expect(kept(files, probes)).toEqual(markers(probes));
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
  private static final Map<String, String> CACHE, MONIKERS = new HashMap<>();
  private static final Map<String, String> BRACED = new HashMap<>() {{ put("g", "7"); }};
  static final Map<String, String> LOOSE = new HashMap<>();
  static {
    A.add("a"); B.add("b"); CLONED.add("c");
    RECENT.put("a", "1"); FLIMSY.put("b", "2"); MADE.put("c", "3"); OWN.put("d", "4");
    SHARED.put("e", "5"); BARE.put("f", "6");
    LOOSE.put("i", "9"); BRACED.put("j", "10"); CACHE = new HashMap<>(); MONIKERS.put("k", "l");
  }
  private static Map<String, String> baked() { return new LinkedHashMap<>(16, 0.75f, true); }
  public static boolean has(String s) { return B.contains(s) || CLONED.contains(s); }
  public static String find(String k) {
    return RECENT.get(k) + FLIMSY.get(k) + MADE.get(k) + OWN.get(k) + SHARED.get(k) + BARE.get(k)
      + BRACED.get(k) + LOOSE.get(k) + MONIKERS.get(k);
  }
  public static void stow(String k, String v) {
    CACHE.put(k, v);
  }
}
class Loft<K, V> extends LinkedHashMap<K, V> { Loft() { super(16, 0.75f, true); } }
`,
    };
    const probes: Probe[] = [
      ...fields('Attic.java', ['RECENT', 'FLIMSY', 'MADE', 'OWN', 'SHARED', 'BRACED', 'LOOSE']),
      ['collection', 'Attic.java', 'B = new ArrayList'],
      ['collection', 'Attic.java', 'MONIKERS = new'],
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
  enum Niche { A; final List<String> trinkets = new ArrayList<>(); }
  enum Tempo { ON { final List<String> log = new ArrayList<>(); } }
  private static final Map<String, Niche> NICHES = new HashMap<>();
  private static final Map<String, Tempo> TEMPOS = new HashMap<>();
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
    NICHES.put("a", Niche.A); TEMPOS.put("a", Tempo.ON);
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
  public static void nichePut(String k, String v) { NICHES.get(k).trinkets.add(v); }
  public static Tempo tempoOf(String k) { return TEMPOS.get(k); }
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
      ...fields('Bins.java', ['RAW', 'WILD', 'EACH', 'ROOTS', 'NICHES', 'TEMPOS']),
    ];
    const dropped = fields('Bins.java', ['HUES', 'MOTTOS', 'SIZED']);

    expect(kept(files, [...probes, ...dropped])).toEqual(markers(probes));
  });

  it('keeps a field whose line starts another field, unless the finding has a column', () => {
    const outside = `package quokka;\nclass Spare { private static Set<Long> Z = new HashSet<>(); }\n`;
    const files = {
      'Gemel.java': `package quokka;
${IMPORTS}public class Gemel {
  private static Set<Long> X = new HashSet<>(); private static Set<Long> Y = new HashSet<>();
  static { X.add(1L); Y.add(2L); }
  public static void put(long k) { Y.add(k); }
  public static boolean has(long k) { return X.contains(k); }
}
`,
      'src/test/java/quokka/Spare.java': outside,
    };
    const unknown: Probe = ['collection', 'Gemel.java', 'Set<Long> X'];
    const notSource: Probe = ['collection', 'src/test/java/quokka/Spare.java', 'Set<Long> Z'];
    const atX: Probe = ['collection', 'Gemel.java', 'Set<Long> X', 3];
    const atY: Probe = ['collection', 'Gemel.java', 'Set<Long> Y', 49];

    expect(kept(files, [unknown, atX, atY, notSource])).toEqual(markers([unknown, atY, notSource]));
  });
});
