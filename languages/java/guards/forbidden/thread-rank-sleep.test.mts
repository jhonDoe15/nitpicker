import { describe, expect, it } from 'vitest';
import { PACING_NOTE, THREAD_FILE, noteOf } from '../test-support/thread-source.mts';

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
const POOL = '  private final ExecutorService pool = Executors.newSingleThreadExecutor();';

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
        POOL,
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
        POOL,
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
