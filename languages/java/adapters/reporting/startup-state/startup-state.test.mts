import { describe, expect, it } from 'vitest';
import { fieldOf, textOf } from '../../../../../shared/values/readers.mts';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../../../core/diff/git/test-support/git-repository.mts';
import { lazyStartupFacts } from './startup-only.mts';
import { withoutStartupOnlyState } from './startup-state.mts';

const { temporaryRoot } = useGitFixtures();
const MAIN = 'src/main/java';
const ENTRIES = {
  write: ['spotbugs', 'ST_WRITE_TO_STATIC_FROM_INSTANCE_METHOD'],
  atomic: ['pmd', 'AtomicGetThenSet'],
  collection: ['pmd', 'MutableStaticCollection'],
} as const;

/** A finding of one of the rules on the line of a file holding the marker text. */
type Probe = readonly [keyof typeof ENTRIES, string, string];
type Files = Readonly<Record<string, string>>;

function pathOf(file: string): string {
  return file.includes('/') ? file : `${MAIN}/quokka/${file}`;
}

function findingOf(files: Files, [kind, file, marker]: Probe) {
  const lines = (files[file] ?? '').split('\n');
  const line = lines.findIndex((text) => text.includes(marker)) + 1;
  if (line === 0) {
    throw new Error(`no ${marker} in ${file}`);
  }
  const [tool, rule] = ENTRIES[kind];
  return { tool, rule, path: pathOf(file), location: { line }, marker };
}

/** The markers of the probes the filter keeps. */
function kept(files: Files, probes: readonly Probe[], roots: readonly string[] = [MAIN]): string[] {
  const root = temporaryRoot('startup-state-');
  writeFiles(root, Object.fromEntries(Object.entries(files).map(([f, t]) => [pathOf(f), t])));
  const findings = probes.map((probe) => findingOf(files, probe));
  const startup = lazyStartupFacts({ projectRoot: root, sourceRoots: roots });
  return withoutStartupOnlyState(findings, startup).map((finding) =>
    textOf(fieldOf(finding, 'marker')),
  );
}

const LANTERN = `package quokka;
import java.util.List; import java.util.concurrent.atomic.AtomicBoolean;
@org.springframework.stereotype.Component
public class Lantern {
  static final Class<?> KIND = Lantern.class;
  static List<String> petals;
  static boolean lit;
  static final AtomicBoolean stocked = new AtomicBoolean();
  @javax.annotation.PostConstruct
  public void kindle() {
    petals = List.of();
    if (!stocked.get()) {
      stocked.set(true);
    }
    switch (petals.size()) {
      case 0 -> lit = true;
      default -> lit = false;
    }
  }
  public void flipflop(boolean on) {
    lit = on;
  }
}
`;

const BEACON = `package quokka;
import java.util.List; import java.util.concurrent.ExecutorService;
import java.util.concurrent.atomic.AtomicBoolean; import javax.annotation.PostConstruct;
@org.springframework.stereotype.Component
public class Beacon {
  static List<String> petals;
  static boolean lit;
  static final AtomicBoolean stocked = new AtomicBoolean();
  static ExecutorService oven;
  @PostConstruct
  public void kindle() {
    petals = List.of();
    if (!stocked.get()) {
      stocked.set(true);
    }
    switch (petals.size()) {
      case 0 -> lit = true;
      case 1 -> oven.submit(() -> lit = false);
      default -> {
        oven.submit(() -> {
          lit = petals.isEmpty();
        });
      }
    }
    switch (petals.size()) {
      case 2:
        oven.execute(() -> lit = !lit);
        break;
      case 3:
        Runnable aftwards = () -> lit = petals.size() > 4;
        Runnable other = petals.isEmpty() ? null : () -> lit = petals.size() > 5;
        break;
      default:
        break;
    }
    Runnable plucky = switch (petals.size()) {
      case 9 -> () -> lit = petals.size() > 9;
      default -> null;
    };
    oven.execute(() -> stocked.compareAndSet(true, false));
    new Thread(new Runnable() {
      public void run() {
        lit = petals.size() > 3;
      }
    }).start();
    class Nook {
      void go() {
        lit = petals.size() > 6;
      }
    }
  }
  public void flipflop(boolean on) {
    lit = on;
  }
}
`;

const BARRED = `package quokka;
import java.util.HashSet; import java.util.List; import java.util.Set;
public class Pantry {
  private static final Set<String> BARRED = new HashSet<>();
  private static final Set<String> WELCOME = new HashSet<>();
  static final Set<String> COMMON = new HashSet<>();
  private final boolean empty = BARRED.isEmpty();
  static {
    BARRED.addAll(List.of("a"));
    stockUp();
  }
  private static void stockUp() {
    WELCOME.add("b");
  }
  static boolean barred(String name) {
    return BARRED.contains(name) && !WELCOME.isEmpty();
  }
}
`;

const HOOKSET: Files = {
  'Orchard.java': `package quokka;
import jakarta.annotation.PostConstruct; import org.springframework.stereotype.Component;
@SuppressWarnings({"unused", "rawtypes"}) @Component @Deprecated
public class Orchard {
  static String stocked, aftwards;
  @PostConstruct
  private void ripen() {
    stocked = "x";
    gather();
  }
  private void gather() {
    aftwards = "y";
  }
}
`,
  'Mimic.java': `package quokka;
public class Mimic extends play.PlayPlugin {
  static String gear; @Override public void onApplicationStart() {
    gear = "on";
  }
}
`,
};

const BEANS: Files = {
  'Bramble.java': `package quokka;
import java.util.concurrent.atomic.AtomicBoolean;
@org.springframework.stereotype.Component
@org.springframework.context.annotation.Scope("prototype")
public class Bramble {
  static String plinth;
  static final AtomicBoolean steeped = new AtomicBoolean();
  @javax.annotation.PostConstruct
  void ripen() {
    plinth = "x";
    if (!steeped.get()) {
      steeped.set(true);
    }
  }
}
`,
  'Fennel.java': `package quokka;
@org.springframework.web.context.annotation.RequestScope
@org.springframework.stereotype.Component
public class Fennel { static int mintle; @jakarta.annotation.PostConstruct void mintify() {
    mintle = 1;
  }
}
`,
  'Pebble.java': `package quokka;
public class Pebble { static int count; @jakarta.annotation.PostConstruct void tuneUp() {
    count = 2;
  }
}
`,
  'Thicket.java': `package quokka;
@jakarta.ws.rs.Path("/zq")
@org.springframework.stereotype.Component
public class Thicket { static int spotted; @jakarta.annotation.PostConstruct void open() {
    spotted = 3;
  }
}
`,
  'Drowse.java': `package quokka;
@org.springframework.context.annotation.Lazy
@org.springframework.stereotype.Component
public class Drowse { static int stirred; @jakarta.annotation.PostConstruct void stir() {
    stirred = 8;
  }
}
`,
  'Sunny.java': `package quokka;
@org.springframework.stereotype.Service
public class Sunny { static int ok; @jakarta.annotation.PostConstruct void poised() {
    ok = 4;
  }
}
`,
  'Monolith.java': `package quokka;
import org.springframework.beans.factory.config.ConfigurableBeanFactory;
@org.springframework.stereotype.Service
@org.springframework.context.annotation.Scope(ConfigurableBeanFactory.SCOPE_SINGLETON)
public class Monolith implements org.springframework.beans.factory.InitializingBean {
  static int set; public void afterPropertiesSet() {
    set = 5;
  }
}
`,
  'Driftwood.java': `import org.springframework.beans.factory.InitializingBean;
public class Driftwood implements InitializingBean {
  static int set; @Override public void afterPropertiesSet() {
    set = 6;
  }
}
`,
  'Hearth.java': `package quokka;
@jakarta.enterprise.context.ApplicationScoped
public class Hearth { static int up; @jakarta.annotation.PostConstruct void up() {
    up = 7;
  }
}
`,
};

const REACHED: Files = {
  'Almanac.java': `package quokka;
import java.util.HashMap; import java.util.Map;
@org.springframework.stereotype.Service
public class Almanac {
  private static final Map<String, String> ENTRIES = new HashMap<>();
  @jakarta.annotation.PostConstruct
  public void rewhirl() {
    ENTRIES.clear();
  }
}
`,
  'Steward.java':
    'public class Steward { Almanac almanac; public void tend() { almanac.rewhirl(); } }\n',
  'Tariff.java': `package quokka;
import java.util.HashMap; import java.util.Map;
import org.springframework.scheduling.annotation.Scheduled;
@org.springframework.stereotype.Component
public class Tariff {
  private static final Map<String, Double> FARES = new HashMap<>();
  static long polledAt;
  @jakarta.annotation.PostConstruct
  void coax() { poll(); }
  @Scheduled(fixedDelay = 60000)
  private void poll() {
    FARES.put("zork", 1.0);
    polledAt = System.currentTimeMillis();
  }
}
`,
  'Brook.java': `package quokka;
import java.util.ArrayList; import java.util.List;
@org.springframework.stereotype.Component
public class Brook implements jakarta.jms.MessageListener {
  private static final List<String> TAIL = new ArrayList<>();
  static Object freshling;
  @jakarta.annotation.PostConstruct
  void start() { onMessage(null); new Chore().run(); }
  public void onMessage(jakarta.jms.Message message) {
    TAIL.add("m");
    freshling = message;
  }
}
`,
  'Chore.java': `package quokka;
class Chore implements Runnable { static boolean jogged; public void run() {
    jogged = true;
  }
}
`,
  'Dials.java': `package quokka;
public class Dials { public static final Dials DEFAULT = new Dials(); static int hatched;
  public Dials() {
    hatched++;
  }
}
`,
};

const QUILT = `package quokka;
import java.util.*;
public class Quilt {
  private static final Map<String, Integer> TAPS = new HashMap<>();
  private static final List<String> BINS = new ArrayList<>();
  private static final Map<String, Integer> PEGS = new HashMap<>();
  private static final List<String> NICKED = new ArrayList<>();
  private static final List<String> BARED = new ArrayList<>();
  private static final List<String> MIMEO = new ArrayList<>();
  private static final List<String> LOOKED = new ArrayList<>();
  static {
    TAPS.put("a", 0); BINS.add("x"); PEGS.put("k", 1); NICKED.add("y");
    BARED.add("z"); MIMEO.add("w"); LOOKED.add("r");
  }
  public static void tap(String k) { TAPS.computeIfPresent(k, (key, v) -> v + 1); }
  public static void grab(int i, String w) { BINS.set(i, w); }
  public static void shed(String k) { PEGS.keySet().remove(k); }
  public static void nick(String v) { Collections.addAll(NICKED, v); }
  public static List<String> bared() { return BARED; }
  public static void copy() { List<String> other = MIMEO; other.clear(); }
  public static boolean has(String r) { return LOOKED.contains(r) && LOOKED.size() > 1; }
}
`;

const SHELLFIX = `package quokka;
import java.util.ArrayList; import java.util.List;
public class Shell {
  private static final List<String> MYNE = new ArrayList<>();
  static class Pouch {
    private static final List<String> GLYPHS = new ArrayList<>();
    static { GLYPHS.add("pipkin"); }
  }
  static class Sprout {
    private static final List<String> PIPS = new ArrayList<>();
    static { PIPS.add("pipkin"); }
  }
  static class Tulip { static { enlist("a"); } }
  static class Daisy { static { enlist("b"); } }
  static { Sprout.PIPS.add("rind"); }
  private static void enlist(String name) { MYNE.add(name); }
  public void tend(String s) { Pouch.GLYPHS.add(s); }
}
`;

const WICKET = `package quokka;
@org.springframework.stereotype.Service
public class Wicket {
  static boolean open; @javax.annotation.PostConstruct public void ripen() {
    open = true;
  }
}
`;

/** Runs the filter over the dropped and the kept probes and returns what it keeps. */
function check(files: Files, dropped: readonly Probe[], stays: readonly Probe[]): string[] {
  return kept(files, [...dropped, ...stays]);
}

function markers(probes: readonly Probe[]): string[] {
  return probes.map(([, , marker]) => marker);
}

describe('writes in start hooks', () => {
  it('drops writes a hook makes itself, and nothing of a hook that hands work off', () => {
    const at = (file: string, kind: Probe[0], marker: string): Probe => [kind, file, marker];
    const once = [
      at('Lantern.java', 'write', 'petals = List.of()'),
      at('Lantern.java', 'atomic', 'stocked.set(true)'),
      at('Lantern.java', 'write', 'case 0 -> lit = true'),
    ];
    const handed = [
      at('Lantern.java', 'write', 'lit = on'),
      at('Beacon.java', 'write', 'petals = List.of()'),
      at('Beacon.java', 'atomic', 'stocked.set(true)'),
      at('Beacon.java', 'write', 'case 0 -> lit = true'),
      at('Beacon.java', 'write', 'oven.submit(() -> lit = false)'),
      at('Beacon.java', 'write', 'lit = petals.isEmpty()'),
      ...[4, 5, 9, 3, 6].map((size) =>
        at('Beacon.java', 'write', `lit = petals.size() > ${String(size)}`),
      ),
      at('Beacon.java', 'atomic', 'stocked.compareAndSet'),
    ];
    const files = { 'Lantern.java': LANTERN, 'Beacon.java': BEACON };

    expect(check(files, once, handed)).toEqual(markers(handed));
  });

  it('recognises a @PostConstruct bean method and a plugin start method, nothing else', () => {
    const once: Probe[] = [
      ['write', 'Orchard.java', 'stocked = "x"'],
      ['write', 'Mimic.java', 'gear = "on"'],
    ];
    const notHooks: Probe[] = [['write', 'Orchard.java', 'aftwards = "y"']];

    expect(check(HOOKSET, once, notHooks)).toEqual(markers(notHooks));
  });

  it('counts a hook only on a bean whose every annotation is a Spring stereotype', () => {
    const singletons: Probe[] = [['write', 'Sunny.java', 'ok = 4']];
    const others: Probe[] = [
      ['write', 'Monolith.java', 'set = 5'],
      ['write', 'Hearth.java', 'up = 7'],
      ['write', 'Bramble.java', 'plinth = "x"'],
      ['atomic', 'Bramble.java', 'steeped.set(true)'],
      ['write', 'Fennel.java', 'mintle = 1'],
      ['write', 'Pebble.java', 'count = 2'],
      ['write', 'Thicket.java', 'spotted = 3'],
      ['write', 'Driftwood.java', 'set = 6'],
      ['write', 'Drowse.java', 'stirred = 8'],
    ];

    expect(check(BEANS, singletons, others)).toEqual(markers(others));
  });

  it('keeps hooks other code calls and methods a framework may call at runtime', () => {
    const open: Probe[] = [
      ['write', 'Almanac.java', 'ENTRIES.clear()'],
      ['collection', 'Almanac.java', 'Map<String, String> ENTRIES'],
      ['write', 'Tariff.java', 'polledAt = System'],
      ['collection', 'Tariff.java', 'Map<String, Double> FARES'],
      ['write', 'Brook.java', 'freshling = message'],
      ['collection', 'Brook.java', 'List<String> TAIL'],
      ['write', 'Chore.java', 'jogged = true'],
      ['write', 'Dials.java', 'hatched++'],
    ];

    expect(check(REACHED, [], open)).toEqual(markers(open));
  });

  it('counts callers in every module it is given', () => {
    const wicket = 'core/src/main/java/quokka/Wicket.java';
    const caller =
      'package quokka;\nclass Porter { Wicket wicket; void h() { wicket.ripen(); } }\n';
    const files = { [wicket]: WICKET, 'web/src/main/java/quokka/Porter.java': caller };
    const probe: Probe = ['write', wicket, 'open = true'];

    expect(kept(files, [probe], ['core/src/main/java'])).toEqual([]);
    expect(kept(files, [probe], ['core/src/main/java', 'web/src/main/java'])).toEqual([
      'open = true',
    ]);
  });
});

describe('static collections filled at startup', () => {
  it('drops a collection only its own class initialisation fills', () => {
    const filled: Probe[] = [['collection', 'Pantry.java', 'Set<String> BARRED']];
    const others: Probe[] = [
      ['collection', 'Pantry.java', 'Set<String> WELCOME'],
      ['collection', 'Pantry.java', 'Set<String> COMMON'],
      ['collection', 'Pantry.java', 'public class Pantry'],
    ];

    expect(check({ 'Pantry.java': BARRED }, filled, others)).toEqual(markers(others));
  });

  it('keeps a collection any use outside startup code may change', () => {
    const field = (name: string): Probe => ['collection', 'Quilt.java', `> ${name} =`];
    const changed = ['TAPS', 'BINS', 'PEGS', 'NICKED', 'BARED', 'MIMEO'].map(field);

    expect(check({ 'Quilt.java': QUILT }, [field('LOOKED')], changed)).toEqual(markers(changed));
  });

  it('counts class initialisation only for the initialised class', () => {
    const field = (name: string): Probe => ['collection', 'Shell.java', `> ${name} =`];
    const shared = ['GLYPHS', 'PIPS', 'MYNE'].map(field);

    expect(check({ 'Shell.java': SHELLFIX }, [], shared)).toEqual(markers(shared));
  });
});

describe('findings the filter cannot place', () => {
  it('keeps them and leaves other rules alone', () => {
    const write = findingOf({ 'Lantern.java': LANTERN }, ['write', 'Lantern.java', 'petals =']);
    const root = temporaryRoot('startup-state-');
    writeFiles(root, { [write.path]: LANTERN });
    const roots = lazyStartupFacts({ projectRoot: root, sourceRoots: [MAIN] });
    const other = { ...write, rule: 'Other' };
    const unplaced = [
      { ...write, location: undefined },
      { ...write, path: `${MAIN}/quokka/Missing.java` },
      { ...write, location: { line: 999 } },
    ];

    expect(withoutStartupOnlyState([other], roots)).toEqual([other]);
    expect(withoutStartupOnlyState(unplaced, roots)).toEqual(unplaced);
  });
});
