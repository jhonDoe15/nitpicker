import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { readForbiddenApiFindings } from '../forbidden-apis.mts';
import { createGuardProjects } from '../test-support/guard-project.mts';
import { PACING_NOTE, THREAD_FILE, noteOf } from '../test-support/thread-source.mts';
import { threadNote } from './thread-rank.mts';

/** The thread-sleep note for `lines` in a class declared by `header`. */
function slept(lines: readonly string[], header?: string): string | undefined {
  return noteOf('thread-sleep', lines, THREAD_FILE, header);
}

/** A loop that sleeps on the marked line, inside a method made of `head`. */
function loop(head: readonly string[], condition: string): string[] {
  return [...head, `    ${condition} {`, '      Thread.sleep(5); // here', '    }', '  }'];
}

const RUN = ['  @Override', '  public void run() {'];
const PLAIN = ['  void work() throws Exception {'];

describe('threadNote for thread-sleep', () => {
  it.each([
    ['a stop-flag loop in run()', loop(RUN, 'while (!stopped)')],
    [
      'an interrupt-checked loop in run()',
      loop(RUN, 'while (!Thread.currentThread().isInterrupted())'),
    ],
    ['a loop on an atomic stop flag in run()', loop(RUN, 'while (!stopped.get())')],
    [
      'an endless loop in a submitted task',
      [
        '  void begin() {',
        '    pool.submit(() -> {',
        '      while (true) {',
        '        Thread.sleep(5); // here',
        '      }',
        '    });',
        '  }',
      ],
    ],
    [
      'a stop-flag loop in run() of an anonymous task',
      [
        '  void begin() {',
        '    pool.execute(new Runnable() {',
        '      public void run() {',
        '        while (!stopped) {',
        '          Thread.sleep(5); // here',
        '        }',
        '      }',
        '    });',
        '  }',
      ],
    ],
    [
      'a retry loop with a literal bound',
      loop(PLAIN, 'for (int attempt = 1; attempt <= 3; attempt++)'),
    ],
    [
      'a retry loop with a small constant bound',
      ['  private static final int TRIES = 5;', ...loop(PLAIN, 'for (int i = 0; i < TRIES; i++)')],
    ],
    [
      'a shutdown drain',
      loop(['  @PreDestroy', '  void stop() throws Exception {'], 'while (!queue.isEmpty())'),
    ],
  ])('ranks a sleep in %s low', (_, lines) => {
    expect(slept(lines)).toBe(PACING_NOTE);
  });

  it.each([
    ['a stop-flag loop a caller runs', loop(PLAIN, 'while (!ready)')],
    ['a poll on a call', loop(RUN, 'while (!ready())')],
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
      'a retry loop with a large bound',
      [
        '  private static final int TRIES = 100;',
        ...loop(PLAIN, 'for (int i = 0; i < TRIES; i++)'),
      ],
    ],
    [
      'a retry loop with a changeable bound',
      ['  private static int TRIES = 5;', ...loop(PLAIN, 'for (int i = 0; i < TRIES; i++)')],
    ],
    [
      'a retry loop with a bound from a parameter',
      loop(['  void work(int n) throws Exception {'], 'for (int i = 0; i < n; i++)'),
    ],
    [
      'a retry loop that resets its counter',
      [
        ...PLAIN,
        '    for (int i = 0; i < 3; i++) {',
        '      Thread.sleep(5); // here',
        '      if (failed()) {',
        '        i = 0;',
        '      }',
        '    }',
        '  }',
      ],
    ],
    ['a loop over items', loop(PLAIN, 'for (Long id : ids)')],
    [
      'a loop under a lock',
      [
        ...RUN,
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
      loop(['  synchronized void work() throws Exception {'], 'for (int i = 0; i < 3; i++)'),
    ],
    [
      'a retry after an explicit lock',
      loop([...PLAIN, '    lock.lock();'], 'for (int i = 0; i < 3; i++)'),
    ],
    [
      'a request handler',
      loop(
        ['  @GetMapping("/wait")', '  String poll() throws Exception {'],
        'for (int i = 0; i < 3; i++)',
      ),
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
        ...RUN,
        '    while (!stopped) {',
        '      items.forEach(item -> Thread.sleep(5)); // here',
        '    }',
        '  }',
      ],
    ],
    [
      'a lambda block in a loop',
      [
        ...RUN,
        '    while (!stopped) {',
        '      pool.submit(() -> {',
        '        Thread.sleep(5); // here',
        '      });',
        '    }',
        '  }',
      ],
    ],
    [
      'an endless loop in a lambda the caller runs',
      [
        '  void each() {',
        '    items.forEach(item -> {',
        '      while (true) {',
        '        Thread.sleep(5); // here',
        '      }',
        '    });',
        '  }',
      ],
    ],
    [
      'an endless loop in a field-initializer lambda',
      [
        '  private final Runnable poll = () -> {',
        '    while (true) {',
        '      Thread.sleep(5); // here',
        '    }',
        '  };',
      ],
    ],
    ['a field initializer', ['  private final long slept = Sleeper.sleep(5); // here']],
  ])('keeps a sleep in %s failing', (_, lines) => {
    expect(slept(lines)).toBeUndefined();
  });

  it('keeps a retry in a request-handling class failing', () => {
    const retry = loop(PLAIN, 'for (int i = 0; i < 3; i++)');
    expect(slept(retry, '@RestController class Work {')).toBeUndefined();
    expect(slept(retry, '@Transactional class Work {')).toBeUndefined();
  });
});

describe('threadNote without a place', () => {
  const worker = ['  Work() {', '    worker.start(); // here', '  }'];
  const use = { signature: 's', rule: 'new-thread', text: 't', className: 'c', fileName: 'W.java' };

  it('leaves other rules, other languages, missing sources and lines without the call', () => {
    expect(noteOf('runtime-exec', worker)).toBeUndefined();
    expect(noteOf('new-thread', worker, 'src/main/kotlin/demo/Work.kt')).toBeUndefined();
    expect(threadNote({ ...use, file: THREAD_FILE, line: 1 }, () => undefined)).toBeUndefined();
    expect(noteOf('thread-sleep', worker)).toBeUndefined();
    expect(threadNote({ ...use, file: THREAD_FILE }, () => 'x')).toBeUndefined();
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
      ['java.lang.Thread#sleep(**) [thread-sleep: Do not sleep.]', 10],
      ['java.lang.Thread#start() [new-thread: Do not start threads.]', 14],
    ].flatMap(([found, line]) => [
      `ERROR: Forbidden method invocation: ${String(found)}`,
      `ERROR:   in demo.Work (Work.java:${String(line)})`,
    ]);
    const root = guardProjects.project({
      'src/main/java/demo/Work.java': [
        'package demo;',
        '',
        'class Work {',
        '  static {',
        '    worker.start();',
        '  }',
        '  @Override',
        '  public void run() {',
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
      ['descriptive', `Do not sleep. Found: Thread.sleep. ${PACING_NOTE}`],
      ['enforceable', 'Do not start threads. Found: Thread.start.'],
    ]);
  });
});
