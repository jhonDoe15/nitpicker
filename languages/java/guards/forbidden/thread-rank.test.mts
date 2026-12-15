import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { blanked } from '../../ingest/source-text.mts';
import type { ForbiddenUse } from './forbidden-types.mts';
import { threadNote } from './thread-rank.mts';
import { readForbiddenApiFindings } from '../forbidden-apis.mts';
import { createGuardProjects } from '../test-support/guard-project.mts';

const FILE = 'src/main/java/demo/Work.java';
const MARK = '// here';

/** The note for the use on the line marked `// here` in a class body made of `lines`. */
function noteOf(rule: string, lines: readonly string[], file = FILE): string | undefined {
  const source = ['package demo;', '', 'class Work {', ...lines, '}'];
  const line = source.findIndex((text) => text.includes(MARK)) + 1;
  const use: ForbiddenUse = {
    signature: 's',
    rule,
    text: 't',
    className: 'demo.Work',
    fileName: 'Work.java',
    file,
    line,
  };
  return threadNote(use, (wanted) => (wanted === file ? blanked(source.join('\n')) : undefined));
}

const started = (lines: readonly string[]): string | undefined => noteOf('new-thread', lines);
const slept = (lines: readonly string[]): string | undefined => noteOf('thread-sleep', lines);

describe('threadNote for new-thread', () => {
  it.each([
    [
      'a constructor',
      [
        '  Work() {',
        '    Thread t = new Thread(this::listen, "listener");',
        '    t.start(); // here',
        '  }',
      ],
    ],
    [
      'a static initializer',
      ['  static {', '    new Thread(Work::listen).start(); // here', '  }'],
    ],
    ['an instance initializer', ['  {', '    WORKER.start(); // here', '  }']],
    [
      'main',
      [
        '  public static void main(String[] args) {',
        '    new Thread(Work::listen).start(); // here',
        '  }',
      ],
    ],
    [
      'a @PostConstruct method',
      ['  @PostConstruct', '  void begin() {', '    worker.start(); // here', '  }'],
    ],
    [
      'a lifecycle start()',
      ['  @Override', '  public void start() {', '    worker.start(); // here', '  }'],
    ],
    [
      'a private method only startup code calls',
      [
        '  Work() {',
        '    boot();',
        '  }',
        '  private void boot() throws Exception {',
        '    worker.start(); // here',
        '  }',
      ],
    ],
  ])('ranks a thread started once in %s low', (_, lines) => {
    expect(started(lines)).toBe('Started once at startup, so this is a note, not a failure.');
  });

  it.each([
    [
      'per event',
      ['  void onDelete(Event e) {', '    new Thread(() -> cleanup(e)).start(); // here', '  }'],
    ],
    [
      'in a loop',
      [
        '  Work() {',
        '    for (int i = 0; i < 4; i++) {',
        '      new Thread(this::run).start(); // here',
        '    }',
        '  }',
      ],
    ],
    [
      'in a lambda block',
      [
        '  Work(Bus bus) {',
        '    bus.on(e -> {',
        '      new Thread(this::run).start(); // here',
        '    });',
        '  }',
      ],
    ],
    [
      'in an expression lambda',
      ['  Work(Bus bus) {', '    bus.on(e -> new Thread(this::run).start()); // here', '  }'],
    ],
    [
      'in an anonymous class',
      [
        '  Work(Bus bus) {',
        '    bus.on(new Handler() {',
        '      public void handle() {',
        '        worker.start(); // here',
        '      }',
        '    });',
        '  }',
      ],
    ],
    [
      'in a private method a handler also calls',
      [
        '  Work() {',
        '    boot();',
        '  }',
        '  void onEvent(Event e) {',
        '    boot();',
        '  }',
        '  private void boot() {',
        '    worker.start(); // here',
        '  }',
      ],
    ],
    [
      'in a private method called from a loop',
      [
        '  Work() {',
        '    while (more()) {',
        '      boot();',
        '    }',
        '  }',
        '  private void boot() {',
        '    worker.start(); // here',
        '  }',
      ],
    ],
    [
      'in a private method nothing calls',
      ['  private void boot() {', '    worker.start(); // here', '  }'],
    ],
    [
      'in a field initializer',
      ['  private final Thread worker = Threads.start(Work::listen); // here'],
    ],
  ])('keeps a thread started %s failing', (_, lines) => {
    expect(started(lines)).toBeUndefined();
  });
});

describe('threadNote for thread-sleep', () => {
  it.each([
    [
      'a stop-flag worker loop',
      [
        '  void loop() throws Exception {',
        '    while (!stopped) {',
        '      Thread.sleep(interval); // here',
        '    }',
        '  }',
      ],
    ],
    [
      'a do-while poll',
      [
        '  void drain() throws Exception {',
        '    do {',
        '      TimeUnit.SECONDS.sleep(1); // here',
        '    } while (busy());',
        '  }',
      ],
    ],
    [
      'a retry loop with a literal bound',
      [
        '  void send() throws Exception {',
        '    for (int attempt = 1; attempt <= 3; attempt++) {',
        '      Thread.sleep(2000); // here',
        '    }',
        '  }',
      ],
    ],
    [
      'a retry loop with a small constant bound',
      [
        '  private static final int TRIES = 5;',
        '  void send() throws Exception {',
        '    for (int i = 0; i < TRIES; i++) {',
        '      Thread.sleep(2000); // here',
        '    }',
        '  }',
      ],
    ],
  ])('ranks a sleep in %s low', (_, lines) => {
    expect(slept(lines)).toBe(
      'It paces a polling, worker or bounded retry loop, so this is a note, not a failure.',
    );
  });

  it.each([
    [
      'a retry loop with a large bound',
      [
        '  private static final int TRIES = 100;',
        '  void send() throws Exception {',
        '    for (int i = 0; i < TRIES; i++) {',
        '      Thread.sleep(20); // here',
        '    }',
        '  }',
      ],
    ],
    [
      'a loop over items',
      [
        '  void each(List<Long> ids) throws Exception {',
        '    for (Long id : ids) {',
        '      Thread.sleep(100); // here',
        '    }',
        '  }',
      ],
    ],
    [
      'a loop under a lock',
      [
        '  void loop() throws Exception {',
        '    synchronized (lock) {',
        '      while (!stopped) {',
        '        Thread.sleep(5); // here',
        '      }',
        '    }',
        '  }',
      ],
    ],
    [
      'a synchronized method',
      [
        '  synchronized void loop() throws Exception {',
        '    while (!stopped) {',
        '      Thread.sleep(5); // here',
        '    }',
        '  }',
      ],
    ],
    [
      'a request handler',
      [
        '  @GetMapping("/wait")',
        '  String poll() throws Exception {',
        '    while (!ready()) {',
        '      Thread.sleep(5); // here',
        '    }',
        '    return "ok";',
        '  }',
      ],
    ],
    [
      'a cache loader',
      [
        '  final CacheLoader<String, String> loader = new CacheLoader<String, String>() {',
        '    public String load(String key) throws Exception {',
        '      for (int i = 0; i < 3; i++) {',
        '        Thread.sleep(3000); // here',
        '      }',
        '      return key;',
        '    }',
        '  };',
      ],
    ],
    [
      'no loop',
      [
        '  void reindex() throws Exception {',
        '    copy();',
        '    Thread.sleep(60_000); // here',
        '    swap();',
        '  }',
      ],
    ],
    [
      'an expression lambda in a loop',
      [
        '  void loop() {',
        '    while (!stopped) {',
        '      items.forEach(item -> Thread.sleep(5)); // here',
        '    }',
        '  }',
      ],
    ],
    [
      'a lambda block in a loop',
      [
        '  void loop() {',
        '    while (!stopped) {',
        '      pool.submit(() -> {',
        '        Thread.sleep(5); // here',
        '      });',
        '    }',
        '  }',
      ],
    ],
    ['a field initializer', ['  private final long slept = Sleeper.sleep(5); // here']],
  ])('keeps a sleep in %s failing', (_, lines) => {
    expect(slept(lines)).toBeUndefined();
  });
});

describe('threadNote without a place', () => {
  const worker = ['  Work() {', '    worker.start(); // here', '  }'];

  it('leaves other rules, other languages, missing sources and lines without the call', () => {
    expect(noteOf('runtime-exec', worker)).toBeUndefined();
    expect(noteOf('new-thread', worker, 'src/main/kotlin/demo/Work.kt')).toBeUndefined();
    expect(
      threadNote(
        {
          signature: 's',
          rule: 'new-thread',
          text: 't',
          className: 'c',
          fileName: 'W.java',
          file: FILE,
          line: 1,
        },
        () => undefined,
      ),
    ).toBeUndefined();
    expect(noteOf('thread-sleep', worker)).toBeUndefined();
    expect(
      threadNote(
        {
          signature: 's',
          rule: 'new-thread',
          text: 't',
          className: 'c',
          fileName: 'W.java',
          file: FILE,
        },
        () => 'x',
      ),
    ).toBeUndefined();
  });
});

describe('readForbiddenApiFindings with ranked thread uses', () => {
  const guardProjects = createGuardProjects();
  afterEach(() => {
    guardProjects.remove();
  });

  it('reports startup threads and pacing sleeps as notes, per-event threads as failures', () => {
    const report = [
      ['java.lang.Thread#start() [new-thread: Do not start threads.]', 5],
      ['java.lang.Thread#sleep(**) [thread-sleep: Do not sleep.]', 9],
      ['java.lang.Thread#start() [new-thread: Do not start threads.]', 13],
    ].flatMap(([use, line]) => [
      `ERROR: Forbidden method invocation: ${String(use)}`,
      `ERROR:   in demo.Work (Work.java:${String(line)})`,
    ]);
    const root = guardProjects.project({
      'src/main/java/demo/Work.java': [
        'package demo;',
        '',
        'class Work {',
        '  Work() {',
        '    worker.start();',
        '  }',
        '  void loop() throws InterruptedException {',
        '    while (!stopped) {',
        '      Thread.sleep(interval);',
        '    }',
        '  }',
        '  void onEvent(Event e) {',
        '    new Thread(() -> handle(e)).start();',
        '  }',
        '}',
      ].join('\n'),
      'reports/forbidden-apis.txt': report.join('\n'),
    });

    const findings = readForbiddenApiFindings(path.join(root, 'reports'), {
      locate: (packageDirectory, fileName) => `src/main/java/${packageDirectory}/${fileName}`,
      projectRoot: root,
    });

    expect(findings.map(({ classification, message }) => [classification, message])).toEqual([
      [
        'descriptive',
        'Do not start threads. Found: Thread.start. ' +
          'Started once at startup, so this is a note, not a failure.',
      ],
      [
        'descriptive',
        'Do not sleep. Found: Thread.sleep. ' +
          'It paces a polling, worker or bounded retry loop, so this is a note, not a failure.',
      ],
      ['enforceable', 'Do not start threads. Found: Thread.start.'],
    ]);
  });
});
