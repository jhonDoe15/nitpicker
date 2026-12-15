import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../../../core/diff/git/test-support/git-repository.mts';
import { lazyStartupFacts } from './startup-only.mts';
import { withoutStartupOnlyState } from './startup-state.mts';

const { temporaryRoot } = useGitFixtures();
const MAIN = 'src/main/java';
const RULES = {
  write: ['spotbugs', 'ST_WRITE_TO_STATIC_FROM_INSTANCE_METHOD'],
  atomic: ['pmd', 'AtomicGetThenSet'],
  collection: ['pmd', 'MutableStaticCollection'],
} as const;

/** A finding of one of the rules on the line of a file holding the marker text. */
type Probe = readonly [keyof typeof RULES, string, string];
type Files = Readonly<Record<string, string>>;

function pathOf(file: string): string {
  return file.includes('/') ? file : `${MAIN}/demo/${file}`;
}

function findingOf(files: Files, [kind, file, marker]: Probe) {
  const lines = (files[file] ?? '').split('\n');
  const line = lines.findIndex((text) => text.includes(marker)) + 1;
  if (line === 0) {
    throw new Error(`no ${marker} in ${file}`);
  }
  const [tool, rule] = RULES[kind];
  return { tool, rule, path: pathOf(file), location: { line }, marker };
}

/** The markers of the probes the filter keeps. */
function kept(files: Files, probes: readonly Probe[], roots: readonly string[] = [MAIN]): string[] {
  const root = temporaryRoot('startup-state-');
  writeFiles(root, Object.fromEntries(Object.entries(files).map(([f, t]) => [pathOf(f), t])));
  const findings = probes.map((probe) => findingOf(files, probe));
  const startup = lazyStartupFacts({ projectRoot: root, sourceRoots: roots });
  return withoutStartupOnlyState(findings, startup).map(
    (finding) => (finding as { marker: string }).marker,
  );
}

const PLUGIN = `package demo;
import java.util.List; import java.util.concurrent.ExecutorService;
import java.util.concurrent.atomic.AtomicBoolean; import javax.annotation.PostConstruct;
@org.springframework.stereotype.Component
public class AuthPlugin {
  static List<String> ranges;
  static boolean enabled;
  static final AtomicBoolean loaded = new AtomicBoolean();
  static ExecutorService pool;
  @PostConstruct
  public void warm() {
    ranges = List.of();
    if (!loaded.get()) {
      loaded.set(true);
    }
    switch (ranges.size()) {
      case 0 -> enabled = true;
      case 1 -> pool.submit(() -> enabled = false);
      default -> {
        pool.submit(() -> {
          enabled = ranges.isEmpty();
        });
      }
    }
    switch (ranges.size()) {
      case 2:
        pool.execute(() -> enabled = !enabled);
        break;
      case 3:
        Runnable later = () -> enabled = ranges.size() > 4;
        Runnable other = ranges.isEmpty() ? null : () -> enabled = ranges.size() > 5;
        break;
      default:
        break;
    }
    Runnable chosen = switch (ranges.size()) {
      case 9 -> () -> enabled = ranges.size() > 9;
      default -> null;
    };
    pool.execute(() -> loaded.compareAndSet(true, false));
    new Thread(new Runnable() {
      public void run() {
        enabled = ranges.size() > 3;
      }
    }).start();
    class Local {
      void go() {
        enabled = ranges.size() > 6;
      }
    }
  }
  public void toggle(boolean on) {
    enabled = on;
  }
}
`;

const DENY = `package demo;
import java.util.HashSet; import java.util.List; import java.util.Set;
public class Deny {
  private static final Set<String> DENY = new HashSet<>();
  private static final Set<String> ALLOW = new HashSet<>();
  static final Set<String> SHARED = new HashSet<>();
  private final boolean empty = DENY.isEmpty();
  static {
    DENY.addAll(List.of("a"));
    fill();
  }
  private static void fill() {
    ALLOW.add("b");
  }
  static boolean denied(String name) {
    return DENY.contains(name) && !ALLOW.isEmpty();
  }
}
`;

const HOOKS: Files = {
  'Catalog.java': `package demo;
import jakarta.annotation.PostConstruct; import org.springframework.stereotype.Component;
@SuppressWarnings({"unused", "rawtypes"}) @Component @Deprecated
public class Catalog {
  static String loaded, later;
  @PostConstruct
  private void prepare() {
    loaded = "x";
    load();
  }
  private void load() {
    later = "y";
  }
}
`,
  'Warm.java': `package demo;
import play.jobs.*;
@OnApplicationStart
public class Warm extends Job { static int ready; public void doJob() {
    ready = 1;
  }
}
`,
  'Later.java': `package demo;
@play.jobs.OnApplicationStart(async = true)
public class Later extends play.jobs.Job { static int warmed; public void doJob() {
    warmed = 1;
  }
}
`,
  'Traced.java': `package demo;
public class Traced extends play.PlayPlugin {
  static String mode; @Override public void onApplicationStart() {
    mode = "on";
  }
}
`,
  'Kept.java': `package demo;
@org.springframework.stereotype.Component
public class Kept implements Comparable<Kept> { static int seen; @javax.annotation.PostConstruct
  void ready() {
    seen = 1;
  }
  public int compareTo(Kept other) { return 0; }
}
`,
};

const SCOPES: Files = {
  'Req.java': `package demo;
import java.util.concurrent.atomic.AtomicBoolean;
@org.springframework.stereotype.Component
@org.springframework.context.annotation.Scope("prototype")
public class Req {
  static String last;
  static final AtomicBoolean warmed = new AtomicBoolean();
  @javax.annotation.PostConstruct
  void prepare() {
    last = "x";
    if (!warmed.get()) {
      warmed.set(true);
    }
  }
}
`,
  'Ctx.java': `package demo;
@org.springframework.web.context.annotation.RequestScope
@org.springframework.stereotype.Component
public class Ctx { static int made; @jakarta.annotation.PostConstruct void make() {
    made = 1;
  }
}
`,
  'Plain.java': `package demo;
public class Plain { static int count; @jakarta.annotation.PostConstruct void setUp() {
    count = 2;
  }
}
`,
  'Res.java': `package demo;
@jakarta.ws.rs.Path("/r")
@org.springframework.stereotype.Component
public class Res { static int seen; @jakarta.annotation.PostConstruct void open() {
    seen = 3;
  }
}
`,
  'Idle.java': `package demo;
@org.springframework.context.annotation.Lazy
@org.springframework.stereotype.Component
public class Idle { static int woke; @jakarta.annotation.PostConstruct void wake() {
    woke = 8;
  }
}
`,
  'Good.java': `package demo;
@org.springframework.stereotype.Service
public class Good { static int ok; @jakarta.annotation.PostConstruct void ready() {
    ok = 4;
  }
}
`,
  'Single.java': `package demo;
import org.springframework.beans.factory.config.ConfigurableBeanFactory;
@org.springframework.stereotype.Service
@org.springframework.context.annotation.Scope(ConfigurableBeanFactory.SCOPE_SINGLETON)
public class Single implements org.springframework.beans.factory.InitializingBean {
  static int set; public void afterPropertiesSet() {
    set = 5;
  }
}
`,
  'Loose.java': `import org.springframework.beans.factory.InitializingBean;
public class Loose implements InitializingBean {
  static int set; @Override public void afterPropertiesSet() {
    set = 6;
  }
}
`,
  'App.java': `package demo;
@jakarta.enterprise.context.ApplicationScoped
public class App { static int up; @jakarta.annotation.PostConstruct void up() {
    up = 7;
  }
}
`,
};

const CALLED: Files = {
  'Rules.java': `package demo;
import java.util.HashMap; import java.util.Map;
@org.springframework.stereotype.Service
public class Rules {
  private static final Map<String, String> RULES = new HashMap<>();
  @jakarta.annotation.PostConstruct
  public void reload() {
    RULES.clear();
  }
}
`,
  'Admin.java': 'public class Admin { Rules rules; public void handle() { rules.reload(); } }\n',
  'Rates.java': `package demo;
import java.util.HashMap; import java.util.Map;
import org.springframework.scheduling.annotation.Scheduled;
@org.springframework.stereotype.Component
public class Rates {
  private static final Map<String, Double> RATES = new HashMap<>();
  static long refreshedAt;
  @jakarta.annotation.PostConstruct
  void prime() { refresh(); }
  @Scheduled(fixedDelay = 60000)
  private void refresh() {
    RATES.put("usd", 1.0);
    refreshedAt = System.currentTimeMillis();
  }
}
`,
  'Feed.java': `package demo;
import java.util.ArrayList; import java.util.List;
@org.springframework.stereotype.Component
public class Feed implements jakarta.jms.MessageListener {
  private static final List<String> LAST = new ArrayList<>();
  static Object latest;
  @jakarta.annotation.PostConstruct
  void start() { onMessage(null); new Task().run(); }
  public void onMessage(jakarta.jms.Message message) {
    LAST.add("m");
    latest = message;
  }
}
`,
  'Task.java': `package demo;
class Task implements Runnable { static boolean ran; public void run() {
    ran = true;
  }
}
`,
  'Settings.java': `package demo;
public class Settings { public static final Settings DEFAULT = new Settings(); static int created;
  public Settings() {
    created++;
  }
}
`,
};

const ZONES = `package demo;
import java.util.*;
public class Zones {
  private static final Map<String, Integer> HITS = new HashMap<>();
  private static final List<String> SLOTS = new ArrayList<>();
  private static final Map<String, Integer> KEYS = new HashMap<>();
  private static final List<String> ALIASED = new ArrayList<>();
  private static final List<String> EXPOSED = new ArrayList<>();
  private static final List<String> COPIED = new ArrayList<>();
  private static final List<String> READ = new ArrayList<>();
  static {
    HITS.put("a", 0); SLOTS.add("x"); KEYS.put("k", 1); ALIASED.add("y");
    EXPOSED.add("z"); COPIED.add("w"); READ.add("r");
  }
  public static void hit(String k) { HITS.computeIfPresent(k, (key, v) -> v + 1); }
  public static void take(int i, String w) { SLOTS.set(i, w); }
  public static void drop(String k) { KEYS.keySet().remove(k); }
  public static void alias(String v) { Collections.addAll(ALIASED, v); }
  public static List<String> exposed() { return EXPOSED; }
  public static void copy() { List<String> other = COPIED; other.clear(); }
  public static boolean has(String r) { return READ.contains(r) && READ.size() > 1; }
}
`;

const OUTER = `package demo;
import java.util.ArrayList; import java.util.List;
public class Outer {
  private static final List<String> OWN = new ArrayList<>();
  static class Holder {
    private static final List<String> NAMES = new ArrayList<>();
    static { NAMES.add("seed"); }
  }
  static class Seeded {
    private static final List<String> SEEDS = new ArrayList<>();
    static { SEEDS.add("seed"); }
  }
  static class First { static { register("a"); } }
  static class Second { static { register("b"); } }
  static { Seeded.SEEDS.add("outer"); }
  private static void register(String name) { OWN.add(name); }
  public void handle(String s) { Holder.NAMES.add(s); }
}
`;

const GATE = `package demo;
@org.springframework.stereotype.Service
public class Gate {
  static boolean open; @javax.annotation.PostConstruct public void prepare() {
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
  it('drops writes a hook makes itself and keeps those deferred to other threads', () => {
    const at = (kind: Probe[0], marker: string): Probe => [kind, 'AuthPlugin.java', marker];
    const once = [
      at('write', 'ranges = List.of()'),
      at('atomic', 'loaded.set(true)'),
      at('write', 'case 0 -> enabled = true'),
    ];
    const deferred = [
      at('write', 'pool.submit(() -> enabled = false)'),
      at('write', 'enabled = ranges.isEmpty()'),
      at('write', 'pool.execute(() -> enabled = !enabled)'),
      ...[4, 5, 9, 3, 6].map((size) => at('write', `enabled = ranges.size() > ${String(size)}`)),
      at('atomic', 'loaded.compareAndSet'),
      at('write', 'enabled = on'),
    ];

    expect(check({ 'AuthPlugin.java': PLUGIN }, once, deferred)).toEqual(markers(deferred));
  });

  it('recognises a @PostConstruct bean method and a synchronous start job, nothing else', () => {
    const once: Probe[] = [
      ['write', 'Catalog.java', 'loaded = "x"'],
      ['write', 'Warm.java', 'ready = 1'],
    ];
    const later: Probe[] = [
      ['write', 'Catalog.java', 'later = "y"'],
      ['write', 'Later.java', 'warmed = 1'],
      ['write', 'Traced.java', 'mode = "on"'],
      ['write', 'Kept.java', 'seen = 1'],
    ];

    expect(check(HOOKS, once, later)).toEqual(markers(later));
  });

  it('counts a hook only on a bean whose every annotation is a Spring stereotype', () => {
    const singletons: Probe[] = [['write', 'Good.java', 'ok = 4']];
    const others: Probe[] = [
      ['write', 'Single.java', 'set = 5'],
      ['write', 'App.java', 'up = 7'],
      ['write', 'Req.java', 'last = "x"'],
      ['atomic', 'Req.java', 'warmed.set(true)'],
      ['write', 'Ctx.java', 'made = 1'],
      ['write', 'Plain.java', 'count = 2'],
      ['write', 'Res.java', 'seen = 3'],
      ['write', 'Loose.java', 'set = 6'],
      ['write', 'Idle.java', 'woke = 8'],
    ];

    expect(check(SCOPES, singletons, others)).toEqual(markers(others));
  });

  it('keeps hooks other code calls and methods a framework may call at runtime', () => {
    const open: Probe[] = [
      ['write', 'Rules.java', 'RULES.clear()'],
      ['collection', 'Rules.java', 'Map<String, String> RULES'],
      ['write', 'Rates.java', 'refreshedAt = System'],
      ['collection', 'Rates.java', 'Map<String, Double> RATES'],
      ['write', 'Feed.java', 'latest = message'],
      ['collection', 'Feed.java', 'List<String> LAST'],
      ['write', 'Task.java', 'ran = true'],
      ['write', 'Settings.java', 'created++'],
    ];

    expect(check(CALLED, [], open)).toEqual(markers(open));
  });

  it('counts callers in every module it is given', () => {
    const gate = 'core/src/main/java/demo/Gate.java';
    const caller = 'package demo;\nclass Ctl { Gate gate; void h() { gate.prepare(); } }\n';
    const files = { [gate]: GATE, 'web/src/main/java/demo/Ctl.java': caller };
    const probe: Probe = ['write', gate, 'open = true'];

    expect(kept(files, [probe], ['core/src/main/java'])).toEqual([]);
    expect(kept(files, [probe], ['core/src/main/java', 'web/src/main/java'])).toEqual([
      'open = true',
    ]);
  });
});

describe('static collections filled at startup', () => {
  it('drops a collection only its own class initialisation fills', () => {
    const filled: Probe[] = [['collection', 'Deny.java', 'Set<String> DENY']];
    const others: Probe[] = [
      ['collection', 'Deny.java', 'Set<String> ALLOW'],
      ['collection', 'Deny.java', 'Set<String> SHARED'],
      ['collection', 'Deny.java', 'public class Deny'],
    ];

    expect(check({ 'Deny.java': DENY }, filled, others)).toEqual(markers(others));
  });

  it('keeps a collection any use outside startup code may change', () => {
    const field = (name: string): Probe => ['collection', 'Zones.java', `> ${name} =`];
    const changed = ['HITS', 'SLOTS', 'KEYS', 'ALIASED', 'EXPOSED', 'COPIED'].map(field);

    expect(check({ 'Zones.java': ZONES }, [field('READ')], changed)).toEqual(markers(changed));
  });

  it('counts class initialisation only for the initialised class', () => {
    const field = (name: string): Probe => ['collection', 'Outer.java', `> ${name} =`];
    const shared = ['NAMES', 'SEEDS', 'OWN'].map(field);

    expect(check({ 'Outer.java': OUTER }, [], shared)).toEqual(markers(shared));
  });
});

describe('findings the filter cannot place', () => {
  it('keeps them and leaves other rules alone', () => {
    const write = findingOf({ 'AuthPlugin.java': PLUGIN }, [
      'write',
      'AuthPlugin.java',
      'ranges =',
    ]);
    const root = temporaryRoot('startup-state-');
    writeFiles(root, { [write.path]: PLUGIN });
    const roots = lazyStartupFacts({ projectRoot: root, sourceRoots: [MAIN] });
    const other = { ...write, rule: 'Other' };
    const unplaced = [
      { ...write, location: undefined },
      { ...write, path: `${MAIN}/demo/Missing.java` },
      { ...write, location: { line: 999 } },
    ];

    expect(withoutStartupOnlyState([other], roots)).toEqual([other]);
    expect(withoutStartupOnlyState(unplaced, roots)).toEqual(unplaced);
  });
});
