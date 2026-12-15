import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../../../core/diff/git/test-support/git-repository.mts';
import { findingsOf } from '../../typed/java-values.mts';
import { readingFrom, reportBaseOf, writeModules } from '../../test-support/report-base.mts';
import { readJavaFindings } from '../java-reports.mts';
import { lazyStartupFacts } from './startup-only.mts';
import { withoutStartupOnlyState } from './startup-state.mts';

/**
 * Shapes a reviewer showed the startup fact once wrongly dropped: each finding must stay.
 * Fixture files are Java under `src/main/java/demo` unless their name holds a folder.
 */
const { temporaryRoot } = useGitFixtures();
const MAIN = 'src/main/java';
const RULES = {
  write: ['spotbugs', 'ST_WRITE_TO_STATIC_FROM_INSTANCE_METHOD'],
  collection: ['pmd', 'MutableStaticCollection'],
} as const;
type Probe = readonly [keyof typeof RULES, string, string];
type Files = Readonly<Record<string, string>>;

function pathOf(file: string): string {
  return file.includes('/') ? file : `${MAIN}/demo/${file}`;
}

function lineOf(text: string, marker: string): number {
  return text.split('\n').findIndex((line) => line.includes(marker)) + 1;
}

/** The markers of the probes the filter keeps, reading every root that holds a fixture. */
function kept(files: Files, probes: readonly Probe[]): string[] {
  const root = temporaryRoot('startup-reported-');
  writeFiles(root, Object.fromEntries(Object.entries(files).map(([f, t]) => [pathOf(f), t])));
  const findings = probes.map(([kind, file, marker]) => {
    const [tool, rule] = RULES[kind];
    const line = lineOf(files[file] ?? '', marker);
    return { tool, rule, path: pathOf(file), location: { line }, marker };
  });
  const sourceRoots = [MAIN, 'src/main/kotlin'];
  return withoutStartupOnlyState(
    findings,
    lazyStartupFacts({ projectRoot: root, sourceRoots }),
  ).map((finding) => (finding as { marker: string }).marker);
}

function stays(files: Files, probes: readonly Probe[]): void {
  expect(kept(files, probes)).toEqual(probes.map(([, , marker]) => marker));
}

const CACHE = 'import java.util.*;\n';

describe('start hooks the fact no longer trusts', () => {
  it('keeps writes in Spring runners, which run after the server accepts requests', () => {
    const files = {
      'Loader.java': `package demo;
${CACHE}@org.springframework.stereotype.Component
public class Loader implements org.springframework.boot.CommandLineRunner {
  private static final Map<String, String> NAMES = new HashMap<>();
  static String mode;
  @Override public void run(String... args) {
    NAMES.putAll(Map.of());
    mode = "x";
  }
  public static String name(String key) { return NAMES.get(key); }
}
`,
      'Seed.java': `package demo;
@org.springframework.stereotype.Component
public class Seed implements org.springframework.boot.ApplicationRunner {
  static String banner;
  @Override public void run(org.springframework.boot.ApplicationArguments args) {
    banner = "ready";
  }
}
`,
    };

    stays(files, [
      ['collection', 'Loader.java', 'Map<String, String> NAMES'],
      ['write', 'Loader.java', 'mode = "x"'],
      ['write', 'Seed.java', 'banner = "ready"'],
    ]);
  });

  it('reads a scope written before an annotation with an array argument', () => {
    const files = {
      'Proto.java': `package demo;
@org.springframework.context.annotation.Scope("prototype") @SuppressWarnings({"unused"})
@org.springframework.stereotype.Component
public class Proto { static int created; @javax.annotation.PostConstruct void setUp() {
    created = created + 1;
  }
}
`,
    };

    stays(files, [['write', 'Proto.java', 'created = created + 1']]);
  });

  it('counts a Kotlin caller of a hook', () => {
    const files = {
      'Rules.java': `package demo;
${CACHE}@org.springframework.stereotype.Service
public class Rules {
  private static final Map<String, String> RULES = new HashMap<>();
  static String version;
  @javax.annotation.PostConstruct public void reloadRules() {
    RULES.clear();
    version = "v";
  }
  public static String rule(String key) { return RULES.get(key); }
}
`,
      'src/main/kotlin/demo/Admin.kt':
        'package demo\nclass Admin(val rules: Rules) { fun handle() { rules.reloadRules() } }\n',
    };

    stays(files, [
      ['collection', 'Rules.java', 'Map<String, String> RULES'],
      ['write', 'Rules.java', 'version = "v"'],
    ]);
  });

  it('counts a method reference to a hook as a call', () => {
    const files = {
      'Pinger.java': `package demo;
@org.springframework.stereotype.Component
public class Pinger { static long last; @javax.annotation.PostConstruct public void ping() {
    last = 1;
  }
}
`,
      'Clock.java': 'package demo;\nclass Clock { Runnable tick(Pinger p) { return p::ping; } }\n',
    };

    stays(files, [['write', 'Pinger.java', 'last = 1']]);
  });

  it('keeps an overriding hook and every hook of a class that lets this escape', () => {
    const files = {
      'Refresher.java': `package demo;
${CACHE}import java.util.concurrent.*;
@org.springframework.stereotype.Component
public class Refresher implements Runnable {
  private static final Map<String, String> CACHE = new HashMap<>();
  private static long loadedAt;
  private ScheduledExecutorService pool;
  @javax.annotation.PostConstruct @Override public void run() {
    CACHE.clear();
    loadedAt = System.nanoTime();
  }
  @javax.annotation.PostConstruct void schedule() {
    pool.scheduleAtFixedRate(this, 1, 1, TimeUnit.MINUTES);
  }
  public static String find(String key) { return CACHE.get(key); }
}
`,
      'Escape.java': `package demo;
@org.springframework.stereotype.Component
public class Escape { static int seen; @javax.annotation.PostConstruct void ready() {
    seen = 1;
  }
  void share(java.util.List<Object> all) { all.add(this); }
}
`,
    };

    stays(files, [
      ['collection', 'Refresher.java', 'Map<String, String> CACHE'],
      ['write', 'Refresher.java', 'loadedAt = System.nanoTime()'],
      ['write', 'Escape.java', 'seen = 1'],
    ]);
  });

  it('keeps a Play start job that repeats or that code constructs', () => {
    const job = (name: string, extra: string): string => `package demo;
${CACHE}@play.jobs.OnApplicationStart${extra}
public class ${name} extends play.jobs.Job {
  private static final Map<String, String> CACHE = new HashMap<>();
  static long loadedAt;
  @Override public void doJob() {
    CACHE.clear();
    loadedAt = System.nanoTime();
  }
  public static String find(String key) { return CACHE.get(key); }
}
`;
    const files = {
      'Every.java': job('Every', ' @play.jobs.Every("10min")'),
      'Reload.java': job('Reload', ''),
      'Admin.java':
        'package demo;\nclass Admin { public static void reload() { new Reload().now(); } }\n',
      'Sync.java': job('Sync', ''),
      'src/main/kotlin/demo/Ops.kt': 'package demo\nfun sync() = Sync().now()\n',
    };

    stays(
      files,
      ['Every', 'Reload', 'Sync'].flatMap((name): Probe[] => [
        ['collection', `${name}.java`, 'Map<String, String> CACHE'],
        ['write', `${name}.java`, 'loadedAt = System.nanoTime()'],
      ]),
    );
  });
});

describe('static collections the fact no longer trusts', () => {
  it('names each field of a declaration by its own variable', () => {
    const files = {
      'Pair.java': `package demo;
${CACHE}public class Pair {
  private static final List<String> A = new ArrayList<>(), B = new ArrayList<>();
  static { A.add("a"); }
  static boolean has(String s) { return A.contains(s); }
  public static void put(String s) { B.add(s); }
}
`,
    };

    stays(files, [['collection', 'Pair.java', 'B = new ArrayList']]);
  });

  it('keeps collections whose reads change them or whose elements are changed', () => {
    const files = {
      'Lru.java': `package demo;
${CACHE}public class Lru {
  private static final Map<String, String> LRU = new LinkedHashMap<>(16, 0.75f, true);
  private static final Map<String, String> WEAK = new WeakHashMap<>();
  private static final Map<String, List<String>> BY_KEY = new HashMap<>();
  private static final Map<String, List<String>> PASSED = new HashMap<>();
  private static final Map<String, String> ORDERED = new LinkedHashMap<>(size(), 0.75f);
  static {
    LRU.put("a", "1"); WEAK.put("b", "2"); BY_KEY.put("a", new ArrayList<>());
    PASSED.put("a", new ArrayList<>()); ORDERED.put("o", "1");
  }
  private static int size() { return 16; }
  public static String find(String k) { return LRU.get(k) + WEAK.get(k) + ORDERED.get(k); }
  public static void add(String k, String v) { BY_KEY.get(k).add(v); }
  public static void fill(String k) { Collections.addAll(PASSED.get(k), "v"); }
}
`,
    };
    const field = (name: string): Probe => ['collection', 'Lru.java', `> ${name} =`];
    const probes = ['LRU', 'WEAK', 'BY_KEY', 'PASSED'].map(field);

    expect(kept(files, [...probes, field('ORDERED')])).toEqual(
      probes.map(([, , marker]) => marker),
    );
  });
});

describe('the report pipeline', () => {
  const RULES_JAVA = `package demo;
${CACHE}@org.springframework.stereotype.Service
public class Rules {
  private static final Map<String, String> RULES = new HashMap<>();
  private static final Set<String> DENY = new HashSet<>();
  static { DENY.add("a"); }
  @javax.annotation.PostConstruct public void reloadRules() {
    RULES.put("k", "v");
  }
  public static boolean denied(String k) { return DENY.contains(k) || RULES.containsKey(k); }
}
`;

  /** The PMD findings of a project with two static collections, with or without a Kotlin caller. */
  function reported(kotlin: string | undefined): string[] {
    const root = temporaryRoot('startup-pipeline-');
    const reports = writeModules(root);
    const java = `${MAIN}/demo/Rules.java`;
    writeFiles(root, {
      [java]: RULES_JAVA,
      ...(kotlin === undefined ? {} : { 'src/main/kotlin/demo/Admin.kt': kotlin }),
    });
    const at = (marker: string) => ({
      ruleId: 'MutableStaticCollection',
      message: { text: 'static collection' },
      locations: [
        {
          physicalLocation: {
            artifactLocation: { uri: `file://${path.join(root, java)}` },
            region: { startLine: lineOf(RULES_JAVA, marker) },
          },
        },
      ],
    });
    const sarif = (name: string, results: readonly object[]) =>
      JSON.stringify({ runs: [{ tool: { driver: { name, rules: [] } }, results }] });
    writeFiles(reports, {
      'pmd.sarif': sarif('PMD', [at('Map<String, String> RULES'), at('Set<String> DENY')]),
      'spotbugs.sarif': sarif('SpotBugs', []),
      'jacoco.xml': '<report name="demo"></report>',
      'format.txt': '',
      'checkstyle.xml': '<checkstyle></checkstyle>',
      'structure.json': '[]',
      'classes.json': JSON.stringify({ files: {}, classes: [] }),
    });
    writeFileSync(path.join(reportBaseOf(root), 'duplicates.json'), JSON.stringify({ runs: [] }));
    writeFileSync(
      path.join(reports, 'manifest.json'),
      JSON.stringify({ sourceRoots: [MAIN], kotlinSourceRoots: ['src/main/kotlin'] }),
    );
    const readout = readingFrom(readJavaFindings)(root, { quick: true });
    return findingsOf(readout.findings)
      .filter(({ rule }) => rule === 'MutableStaticCollection')
      .map(({ location }) => String(location?.line));
  }

  it('drops startup-only collections and reads the Kotlin roots of the manifest', () => {
    const caller =
      'package demo\nclass Admin(val rules: Rules) { fun h() = rules.reloadRules() }\n';

    expect(reported(undefined)).toEqual([]);
    expect(reported(caller)).toEqual([String(lineOf(RULES_JAVA, 'Map<String, String> RULES'))]);
  });
});
