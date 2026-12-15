import { describe, expect, it } from 'vitest';
import { STARTUP_NOTE, THREAD_FILE, noteOf } from '../test-support/thread-source.mts';

const COMPONENT = '@Component class Work {';

/** The new-thread note for `lines` in a class declared by `header`. */
function started(lines: readonly string[], header?: string): string | undefined {
  return noteOf('new-thread', lines, THREAD_FILE, header);
}

describe('threadNote for new-thread', () => {
  it.each([
    [
      'a static initializer',
      ['  static {', '    new Thread(Work::listen).start(); // here', '  }'],
    ],
    [
      'main',
      [
        '  public static void main(String[] args) {',
        '    new Thread(Work::listen).start(); // here',
        '  }',
      ],
    ],
    [
      'a servlet context listener',
      [
        '  @Override',
        '  public void contextInitialized(ServletContextEvent event) {',
        '    worker.start(); // here',
        '  }',
      ],
    ],
    [
      'a container startup hook',
      [
        '  @Override',
        '  public void onStartup(ServletContext context) {',
        '    worker.start(); // here',
        '  }',
      ],
    ],
    [
      'a private method only a static initializer calls',
      [
        '  static {',
        '    boot();',
        '  }',
        '  private static void boot() throws Exception {',
        '    worker.start(); // here',
        '  }',
      ],
    ],
  ])('ranks a thread started once in %s low', (_, lines) => {
    expect(started(lines)).toBe(STARTUP_NOTE);
  });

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
    ['an instance initializer', ['  {', '    WORKER.start(); // here', '  }']],
    [
      'a @PostConstruct method',
      ['  @PostConstruct', '  void begin() {', '    worker.start(); // here', '  }'],
    ],
    [
      'a lifecycle start()',
      ['  @Override', '  public void start() {', '    worker.start(); // here', '  }'],
    ],
  ])('ranks a thread started in %s of a singleton bean low', (_, lines) => {
    expect(started(lines, COMPONENT)).toBe(STARTUP_NOTE);
    expect(started(lines, '@Singleton public final class Work {')).toBe(STARTUP_NOTE);
  });

  it.each([
    ['a plain class', 'class Work {'],
    ['a prototype bean', '@Component @Scope("prototype") class Work {'],
    ['a request-scoped bean', '@Component @RequestScope class Work {'],
    ['a session-scoped bean', '@Service @SessionScope class Work {'],
    ['a bean with an annotation it cannot resolve', '@Component @PerTenant class Work {'],
  ])('keeps a thread started per instance of %s failing', (_, header) => {
    expect(started(['  Work() {', '    worker.start(); // here', '  }'], header)).toBeUndefined();
    expect(
      started(
        ['  @PostConstruct', '  void begin() {', '    worker.start(); // here', '  }'],
        header,
      ),
    ).toBeUndefined();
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
      'in a start() of an anonymous class made with nested parentheses',
      [
        '  void onEvent(Bus bus) {',
        '    bus.on(new Lifecycle(name(1)) {',
        '      @Override',
        '      public void start() {',
        '        worker.start(); // here',
        '      }',
        '    });',
        '  }',
      ],
    ],
    [
      'in the constructor of a nested class',
      ['  static class Inner {', '    Inner() {', '      worker.start(); // here', '    }', '  }'],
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
      'in a private method also passed as a method reference',
      [
        '  Work() {',
        '    boot();',
        '    bus.on(this::boot);',
        '  }',
        '  private void boot() {',
        '    worker.start(); // here',
        '  }',
      ],
    ],
    [
      'in a private method a handler calls through this',
      [
        '  @PostConstruct',
        '  void init() {',
        '    listen();',
        '  }',
        '  void onEvent(String e) {',
        '    this.listen();',
        '  }',
        '  private void listen() {',
        '    new Thread(this::poll).start(); // here',
        '  }',
      ],
    ],
    [
      'in a handler with an annotated parameter',
      [
        '  @PostMapping("/x/{id}")',
        '  void post(@PathVariable("id") String id) {',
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
    expect(started(lines, COMPONENT)).toBeUndefined();
  });
});
