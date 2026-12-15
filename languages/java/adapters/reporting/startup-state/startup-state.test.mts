import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../../../core/diff/git/test-support/git-repository.mts';
import { withoutStartupOnlyState } from './startup-state.mts';

const { temporaryRoot } = useGitFixtures();
const ROOT = 'src/main/java/demo';
const STATIC_WRITE = 'ST_WRITE_TO_STATIC_FROM_INSTANCE_METHOD';

const PLUGIN = `package demo;

import java.util.List;
import play.PlayPlugin;

public class AuthPlugin extends PlayPlugin {
  static List<String> ranges;
  static boolean enabled;

  @Override
  public void afterApplicationStart() {
    ranges = List.of();
    Runnable later = () -> enabled = true;
    new Thread(() -> {
      enabled = false;
    }).start();
    switch (ranges.size()) {
      case 0 -> enabled = true;
      default -> enabled = false;
    }
    new Thread(new Runnable() {
      public void run() {
        enabled = true;
      }
    }).start();
  }

  public void toggle(boolean on) {
    enabled = on;
  }
}
`;

const JOB = `package demo;

import play.jobs.*;


@OnApplicationStart
public class Startup extends Job {
  public void doJob() {
    prepare();
  }

  private void prepare() {
    Holder.monitor.reload();
    Holder.monitor.refresh();
    Holder.monitor.clear();
    Runnable flushing = this::flush;
    new Task().run();
  }

  private void flush() {
    Monitor.models = null;
  }
}
`;

const HOLDER = `package demo;

public class Holder {
  public static Monitor monitor = new Monitor();
}
`;

const MONITOR = `package demo;

public class Monitor {
  static String models;
  static int created;

  public Monitor() {
    created = 1;
  }

  public void reload() {
    models = "read";
  }

  public void refresh() {
    models = "again";
  }

  public void clear() {
    models = null;
  }
}
`;

const OTHERS = {
  'Exporter.java': `package demo;

public class Exporter {
  static String order;

  public Exporter() {
    order = "a,b";
  }
}
`,
  'Exports.java': `package demo;

public class Exports {
  public static void export() {
    new Exporter();
    java.util.function.Supplier<Exporter> make = Exporter::new;
    Holder.monitor.refresh();
  }

  void clear() {
  }
}
`,
  'Task.java': `package demo;

public class Task implements Runnable {
  static boolean ran;

  @Override
  public void run() {
    ran = true;
  }
}
`,
};

const BEANS = {
  'Beans.java': `package demo;

import jakarta.annotation.PostConstruct;
import org.springframework.beans.factory.InitializingBean;

public class Beans implements InitializingBean {
  static String mode;

  @PostConstruct
  void init() {
    mode = "a";
  }

  @Override
  public void afterPropertiesSet() {
    mode = "b";
  }

  public void change() {
    mode = "c";
  }
}
`,
  'Base.java': `package demo;

public abstract class Base<T> extends play.PlayPlugin {
}
`,
  'Traced.java': `package demo;

public class Traced extends Base<String> {
  static String tracer;

  public void onApplicationStart() {
    tracer = "on";
  }
}
`,
  'Loose.java': `import play.PlayPlugin;

public class Loose extends PlayPlugin {
  static String seen;

  @Override public void onLoad() {
    seen = "x";
  }
}
`,
  'Fake.java': `package demo;

public class Fake extends demo.other.PlayPlugin {
  static String seen;

  public void afterApplicationStart() {
    seen = "x";
  }
}
`,
};

function staticWrite(file: string, line: number) {
  return {
    tool: 'spotbugs',
    rule: STATIC_WRITE,
    path: `${ROOT}/${file}`,
    location: { line },
  };
}

function ruleWrite(tool: string, rule: string, file: string, line: number) {
  return { ...staticWrite(file, line), tool, rule };
}

function remaining(files: Readonly<Record<string, string>>, found: readonly object[]): unknown[] {
  const root = temporaryRoot('startup-state-');
  writeFiles(
    root,
    Object.fromEntries(Object.entries(files).map(([name, text]) => [`${ROOT}/${name}`, text])),
  );
  return withoutStartupOnlyState(found, { projectRoot: root, sourceRoots: ['src/main/java'] });
}

function kept(files: Readonly<Record<string, string>>, found: readonly object[]): string[] {
  return remaining(files, found).map((finding) => {
    const { path, location } = finding as ReturnType<typeof staticWrite>;
    return `${path.slice(ROOT.length + 1)}:${String(location.line)}`;
  });
}

const ONCE_FLAG = `package demo;

import java.util.concurrent.atomic.AtomicBoolean;
import play.PlayPlugin;

public class Limits extends PlayPlugin {
  static final AtomicBoolean loaded = new AtomicBoolean();

  @Override
  public void afterApplicationStart() {
    if (!loaded.get()) {
      loaded.set(true);
    }
  }

  public void reload() {
    if (!loaded.get()) {
      loaded.set(true);
    }
  }
}
`;

describe('atomic get-then-set during one-shot startup', () => {
  it('drops the pair in a start hook and keeps it where threads may race', () => {
    const atomic = (line: number) => ruleWrite('pmd', 'AtomicGetThenSet', 'Limits.java', line);

    expect(kept({ 'Limits.java': ONCE_FLAG }, [atomic(12), atomic(18)])).toEqual([
      'Limits.java:18',
    ]);
  });
});

describe('static writes during one-shot startup', () => {
  it('drops a write in a framework start hook and keeps one that may run later', () => {
    const lines = [12, 13, 15, 18, 19, 23, 29];
    const found = lines.map((line) => staticWrite('AuthPlugin.java', line));

    expect(kept({ 'AuthPlugin.java': PLUGIN }, found)).toEqual([
      'AuthPlugin.java:13',
      'AuthPlugin.java:15',
      'AuthPlugin.java:23',
      'AuthPlugin.java:29',
    ]);
  });

  it('follows calls from a startup job and class initialization, stopping at other callers', () => {
    const files = {
      'Startup.java': JOB,
      'Holder.java': HOLDER,
      'Monitor.java': MONITOR,
      ...OTHERS,
    };
    const found = [
      staticWrite('Monitor.java', 8),
      staticWrite('Monitor.java', 12),
      staticWrite('Monitor.java', 16),
      staticWrite('Monitor.java', 20),
      staticWrite('Startup.java', 21),
      staticWrite('Exporter.java', 7),
      staticWrite('Task.java', 8),
      ruleWrite('pmd', 'AssignmentToNonFinalStatic', 'Monitor.java', 8),
      ruleWrite('errorprone', 'StaticAssignmentInConstructor', 'Exporter.java', 7),
    ];

    expect(kept(files, found)).toEqual([
      'Monitor.java:16',
      'Monitor.java:20',
      'Startup.java:21',
      'Exporter.java:7',
      'Task.java:8',
      'Exporter.java:7',
    ]);
  });

  it('reads start hooks from annotations and from supertypes the project extends', () => {
    const found = [
      staticWrite('Beans.java', 11),
      staticWrite('Beans.java', 16),
      staticWrite('Beans.java', 20),
      staticWrite('Traced.java', 7),
      staticWrite('Loose.java', 7),
      staticWrite('Fake.java', 7),
    ];

    expect(kept(BEANS, found)).toEqual(['Beans.java:20', 'Fake.java:7']);
  });

  it('keeps findings it cannot place and leaves other rules alone', () => {
    const other = { tool: 'pmd', rule: 'AvoidUsingVolatile', path: `${ROOT}/Beans.java` };
    const found = [
      staticWrite('Missing.java', 3),
      { ...staticWrite('Beans.java', 11), location: {} },
      staticWrite('Beans.java', 1),
      staticWrite('Beans.java', 8),
      staticWrite('Beans.java', 40),
      other,
    ];

    expect(withoutStartupOnlyState([other], { projectRoot: '/nowhere', sourceRoots: [] })).toEqual([
      other,
    ]);
    expect(remaining(BEANS, found)).toEqual(found);
  });

  it('reads a file outside the source roots on demand', () => {
    const root = temporaryRoot('startup-state-');
    writeFiles(root, { [`${ROOT}/Beans.java`]: BEANS['Beans.java'] });
    const found = [staticWrite('Beans.java', 11), staticWrite('Beans.java', 20)];

    expect(withoutStartupOnlyState(found, { projectRoot: root, sourceRoots: [] })).toEqual([
      found[1],
    ]);
  });
});

const COLLECTIONS = {
  'Lists.java': `package demo;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

public class Lists {
  private static final Set<String> DENY = new HashSet<>();
  private static final List<String> ZONES = new ArrayList<>();
  private static final List<String> LAZY = new ArrayList<>();
  public static final List<String> SHARED = new ArrayList<>();
  private static final List<String> MIXED = new ArrayList<>();
  private static final List<String> HIDDEN = new ArrayList<>();
  private final List<String> own = new ArrayList<>();

  static {
    fill();
    java.util.Collections.addAll(HIDDEN, "h");
  }

  private static void fill() {
    DENY.add("a");
    Lists.MIXED.add("x");
    SHARED.add("s");
  }

  public void loadZones() {
    ZONES.add("utc");
    own.add("o");
  }

  public List<String> lazy() {
    if (LAZY.isEmpty()) {
      LAZY.add("late");
    }
    return LAZY;
  }

  public void more() {
    this.MIXED.add("y");
  }
}
`,
  'Boot.java': `package demo;

import javax.annotation.PostConstruct;

public class Boot {
  @PostConstruct
  void start() {
    new Lists().loadZones();
  }
}
`,
};

describe('static collections filled only during one-shot startup', () => {
  it('drops a private collection that only startup code changes and keeps the others', () => {
    const collection = (line: number) =>
      ruleWrite('pmd', 'MutableStaticCollection', 'Lists.java', line);
    const found = [9, 10, 11, 12, 13, 14, 15, 18].map(collection);
    const missing = ruleWrite('pmd', 'MutableStaticCollection', 'Gone.java', 3);

    expect(kept(COLLECTIONS, [...found, missing])).toEqual([
      'Lists.java:11',
      'Lists.java:12',
      'Lists.java:13',
      'Lists.java:14',
      'Lists.java:15',
      'Lists.java:18',
      'Gone.java:3',
    ]);
  });
});
