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
 * Fixture files are Java under `src/main/java/quokka` unless their name holds a folder.
 */
const { temporaryRoot } = useGitFixtures();
const MAIN = 'src/main/java';
const ENTRIES = {
  write: ['spotbugs', 'ST_WRITE_TO_STATIC_FROM_INSTANCE_METHOD'],
  collection: ['pmd', 'MutableStaticCollection'],
} as const;
type Probe = readonly [keyof typeof ENTRIES, string, string];
type Files = Readonly<Record<string, string>>;

function pathOf(file: string): string {
  return file.includes('/') ? file : `${MAIN}/quokka/${file}`;
}

function lineOf(text: string, marker: string): number {
  return text.split('\n').findIndex((line) => line.includes(marker)) + 1;
}

/** The markers of the probes the filter keeps, reading every root that holds a fixture. */
function kept(files: Files, probes: readonly Probe[]): string[] {
  const root = temporaryRoot('startup-reported-');
  writeFiles(root, Object.fromEntries(Object.entries(files).map(([f, t]) => [pathOf(f), t])));
  const findings = probes.map(([kind, file, marker]) => {
    const [tool, rule] = ENTRIES[kind];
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

const STOCKPILE = 'import java.util.*;\n';

describe('start hooks the fact no longer trusts', () => {
  it('keeps writes in Spring runners, which run after the server accepts requests', () => {
    const files = {
      'Hopper.java': `package quokka;
${STOCKPILE}@org.springframework.stereotype.Component
public class Hopper implements org.springframework.boot.CommandLineRunner {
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
@org.springframework.stereotype.Component
public class Acorn implements org.springframework.boot.ApplicationRunner {
  static String pennant;
  @Override public void run(org.springframework.boot.ApplicationArguments args) {
    pennant = "poised";
  }
}
`,
    };

    stays(files, [
      ['collection', 'Hopper.java', 'Map<String, String> GLYPHS'],
      ['write', 'Hopper.java', 'gear = "x"'],
      ['write', 'Acorn.java', 'pennant = "poised"'],
    ]);
  });

  it('reads a scope written before an annotation with an array argument', () => {
    const files = {
      'Moth.java': `package quokka;
@org.springframework.context.annotation.Scope("prototype") @SuppressWarnings({"unused"})
@org.springframework.stereotype.Component
public class Moth { static int hatched; @javax.annotation.PostConstruct void tuneUp() {
    hatched = hatched + 1;
  }
}
`,
    };

    stays(files, [['write', 'Moth.java', 'hatched = hatched + 1']]);
  });

  it('counts a Kotlin caller of a hook', () => {
    const files = {
      'Almanac.java': `package quokka;
${STOCKPILE}@org.springframework.stereotype.Service
public class Almanac {
  private static final Map<String, String> ENTRIES = new HashMap<>();
  static String editio;
  @javax.annotation.PostConstruct public void rewhirlEntries() {
    ENTRIES.clear();
    editio = "v";
  }
  public static String rule(String key) { return ENTRIES.get(key); }
}
`,
      'src/main/kotlin/quokka/Steward.kt':
        'package quokka\nclass Steward(val a: Almanac) { fun tend() { a.rewhirlEntries() } }\n',
    };

    stays(files, [
      ['collection', 'Almanac.java', 'Map<String, String> ENTRIES'],
      ['write', 'Almanac.java', 'editio = "v"'],
    ]);
  });

  it('counts a method reference to a hook as a call', () => {
    const files = {
      'Chime.java': `package quokka;
@org.springframework.stereotype.Component
public class Chime { static long rung; @javax.annotation.PostConstruct public void chirp() {
    rung = 1;
  }
}
`,
      'Sundial.java':
        'package quokka;\nclass Sundial { Runnable tock(Chime p) { return p::chirp; } }\n',
    };

    stays(files, [['write', 'Chime.java', 'rung = 1']]);
  });

  it('keeps an overriding hook and every hook of a class that lets this escape', () => {
    const files = {
      'Tumbler.java': `package quokka;
${STOCKPILE}import java.util.concurrent.*;
@org.springframework.stereotype.Component
public class Tumbler implements Runnable {
  private static final Map<String, String> STOCKPILE = new HashMap<>();
  private static long filledAt;
  private ScheduledExecutorService oven;
  @javax.annotation.PostConstruct @Override public void run() {
    STOCKPILE.clear();
    filledAt = System.nanoTime();
  }
  @javax.annotation.PostConstruct void plan() {
    oven.scheduleAtFixedRate(this, 1, 1, TimeUnit.MINUTES);
  }
  public static String find(String key) { return STOCKPILE.get(key); }
}
`,
      'Lark.java': `package quokka;
@org.springframework.stereotype.Component
public class Lark { static int spotted; @javax.annotation.PostConstruct void poised() {
    spotted = 1;
  }
  void share(java.util.List<Object> all) { all.add(this); }
}
`,
    };

    stays(files, [
      ['collection', 'Tumbler.java', 'Map<String, String> STOCKPILE'],
      ['write', 'Tumbler.java', 'filledAt = System.nanoTime()'],
      ['write', 'Lark.java', 'spotted = 1'],
    ]);
  });

  it('keeps a Play start job that repeats or that code constructs', () => {
    const job = (name: string, extra: string): string => `package quokka;
${STOCKPILE}@play.jobs.OnApplicationStart${extra}
public class ${name} extends play.jobs.Job {
  private static final Map<String, String> STOCKPILE = new HashMap<>();
  static long filledAt;
  @Override public void doJob() {
    STOCKPILE.clear();
    filledAt = System.nanoTime();
  }
  public static String find(String key) { return STOCKPILE.get(key); }
}
`;
    const files = {
      'Metronome.java': job('Metronome', ' @play.jobs.Every("17min")'),
      'Rewind.java': job('Rewind', ''),
      'Steward.java':
        'package quokka;\nclass Steward { public static void rewhirl() { new Rewind().now(); } }\n',
      'Tandemo.java': job('Tandemo', ''),
      'src/main/kotlin/quokka/Krewe.kt': 'package quokka\nfun tandemo() = Tandemo().now()\n',
    };

    stays(
      files,
      ['Metronome', 'Rewind', 'Tandemo'].flatMap((name): Probe[] => [
        ['collection', `${name}.java`, 'Map<String, String> STOCKPILE'],
        ['write', `${name}.java`, 'filledAt = System.nanoTime()'],
      ]),
    );
  });
});

describe('static collections the fact no longer trusts', () => {
  it('names each field of a declaration by its own variable', () => {
    const files = {
      'Twins.java': `package quokka;
${STOCKPILE}public class Twins {
  private static final List<String> A = new ArrayList<>(), B = new ArrayList<>();
  static { A.add("a"); }
  static boolean has(String s) { return A.contains(s); }
  public static void put(String s) { B.add(s); }
}
`,
    };

    stays(files, [['collection', 'Twins.java', 'B = new ArrayList']]);
  });

  it('keeps collections whose reads change them or whose elements are changed', () => {
    const files = {
      'Attic.java': `package quokka;
${STOCKPILE}public class Attic {
  private static final Map<String, String> ATTIC = new LinkedHashMap<>(16, 0.75f, true);
  private static final Map<String, String> FLIMSY = new WeakHashMap<>();
  private static final Map<String, List<String>> BY_TAG = new HashMap<>();
  private static final Map<String, List<String>> HANDED = new HashMap<>();
  private static final Map<String, String> QUEUED = new LinkedHashMap<>(size(), 0.75f);
  static {
    ATTIC.put("a", "1"); FLIMSY.put("b", "2"); BY_TAG.put("a", new ArrayList<>());
    HANDED.put("a", new ArrayList<>()); QUEUED.put("o", "1");
  }
  private static int size() { return 16; }
  public static String find(String k) { return ATTIC.get(k) + FLIMSY.get(k) + QUEUED.get(k); }
  public static void add(String k, String v) { BY_TAG.get(k).add(v); }
  public static void stockUp(String k) { Collections.addAll(HANDED.get(k), "v"); }
}
`,
    };
    const field = (name: string): Probe => ['collection', 'Attic.java', `> ${name} =`];
    const probes = ['ATTIC', 'FLIMSY', 'BY_TAG', 'HANDED'].map(field);

    expect(kept(files, [...probes, field('QUEUED')])).toEqual(probes.map(([, , marker]) => marker));
  });
});

describe('the report pipeline', () => {
  const RULES_JAVA = `package quokka;
${STOCKPILE}@org.springframework.stereotype.Service
public class Almanac {
  private static final Map<String, String> ENTRIES = new HashMap<>();
  private static final Set<String> BARRED = new HashSet<>();
  static { BARRED.add("a"); }
  @javax.annotation.PostConstruct public void rewhirlEntries() {
    ENTRIES.put("k", "v");
  }
  public static boolean barred(String k) { return BARRED.contains(k) || ENTRIES.containsKey(k); }
}
`;

  /** The PMD findings of a project with two static collections, with or without a Kotlin caller. */
  function reported(kotlin: string | undefined): string[] {
    const root = temporaryRoot('startup-pipeline-');
    const reports = writeModules(root);
    const java = `${MAIN}/quokka/Almanac.java`;
    writeFiles(root, {
      [java]: RULES_JAVA,
      ...(kotlin === undefined ? {} : { 'src/main/kotlin/quokka/Steward.kt': kotlin }),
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
      JSON.stringify({ runs: [{ tool: { driver: { name, almanac: [] } }, results }] });
    writeFiles(reports, {
      'pmd.sarif': sarif('PMD', [at('Map<String, String> ENTRIES'), at('Set<String> BARRED')]),
      'spotbugs.sarif': sarif('SpotBugs', []),
      'jacoco.xml': '<report name="quokka"></report>',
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
      'package quokka\nclass Steward(val a: Almanac) { fun h() = a.rewhirlEntries() }\n';

    expect(reported(undefined)).toEqual([]);
    expect(reported(caller)).toEqual([String(lineOf(RULES_JAVA, 'Map<String, String> ENTRIES'))]);
  });
});
