import { describe, expect, it } from 'vitest';
import { PACING_NOTE, THREAD_FILE, noteOf } from '../test-support/thread-source.mts';

/** The thread-sleep note for `lines` in a `@Component` class. */
function slept(lines: readonly string[], header = '@Component class Work {'): string | undefined {
  return noteOf('thread-sleep', lines, THREAD_FILE, header);
}

/** A loop that sleeps on the marked line, inside a method made of `head`. */
function loop(head: readonly string[], condition: string): string[] {
  return [...head, `    ${condition} {`, '      Thread.sleep(5); // here', '    }', '  }'];
}

const PLAIN = ['  void work() throws Exception {'];
const TX = '  private final TransactionTemplate tx;';
const RETRY = 'for (int attempt = 1; attempt <= 3; attempt++)';

/** Sleeps that a request, a lock, a connection or a transaction waits on keep failing. */
describe('threadNote for a sleep a caller waits on', () => {
  it.each([
    [
      'a request handler with an annotated parameter',
      loop(
        [
          '  @GetMapping("/items/{id}")',
          '  String item(@PathVariable("id") String id) throws Exception {',
        ],
        RETRY,
      ),
    ],
    [
      'a synchronized method with an annotated parameter',
      loop(['  synchronized void work(@Named("x") String x) {'], RETRY),
    ],
    [
      'a servlet doPost',
      loop(['  @Override', '  protected void doPost(Request request, Response response) {'], RETRY),
    ],
    [
      'a doGet without @Override',
      loop(['  protected void doGet(Request request, Response response) {'], RETRY),
    ],
    [
      'an open JDBC connection',
      [
        ...PLAIN,
        '    try (Connection c = dataSource.getConnection()) {',
        `      ${RETRY} {`,
        '        Thread.sleep(5); // here',
        '      }',
        '    }',
        '  }',
      ],
    ],
    [
      'a connection taken earlier',
      loop([...PLAIN, '    Connection c = dataSource.getConnection();'], RETRY),
    ],
    [
      'a transaction callback',
      [
        TX,
        ...PLAIN,
        '    tx.execute(status -> {',
        `      ${RETRY} {`,
        '        Thread.sleep(5); // here',
        '      }',
        '      return null;',
        '    });',
        '  }',
      ],
    ],
    [
      'a stop-flag loop in a transaction callback',
      [
        TX,
        ...PLAIN,
        '    tx.execute(status -> {',
        '      while (!done.get()) {',
        '        Thread.sleep(5); // here',
        '      }',
        '      return null;',
        '    });',
        '  }',
      ],
    ],
    [
      'a private helper a request handler calls',
      [
        '  @GetMapping("/x")',
        '  String get() {',
        '    this.retrySend();',
        '    return "ok";',
        '  }',
        ...loop(['  private void retrySend() throws Exception {'], RETRY),
      ],
    ],
    [
      'a private helper passed as a method reference',
      [
        '  void begin() {',
        '    handlers.add(this::retrySend);',
        '  }',
        ...loop(['  private void retrySend() throws Exception {'], RETRY),
      ],
    ],
    ['a run() without @Override', loop(['  public void run() {'], 'while (!stopped)')],
    [
      'a destroy() without @Override',
      loop(['  public void destroy() throws Exception {'], 'while (!queue.isEmpty())'),
    ],
  ])('keeps a sleep in %s failing', (_, lines) => {
    expect(slept(lines)).toBeUndefined();
  });

  it('ranks a retry in a private helper only a worker calls low', () => {
    const helper = loop(['  private void retrySend() throws Exception {'], RETRY);
    expect(slept(['  void work() {', '    retrySend();', '  }', ...helper])).toBe(PACING_NOTE);
  });
});
