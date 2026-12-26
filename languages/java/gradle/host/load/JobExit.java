package nitpicker.host.load;

import java.util.ArrayList;
import java.util.List;
import java.util.OptionalInt;
import java.util.concurrent.locks.ReentrantLock;
import java.util.function.IntConsumer;

public final class JobExit {
  private final ReentrantLock lock = new ReentrantLock();
  private final List<Thread> hooks = new ArrayList<>();
  private final Thread main;
  private final IntConsumer elsewhere;
  private OptionalInt requested = OptionalInt.empty();
  private boolean halted;
  private boolean leftByMain;
  private boolean hooksStarted;
  private boolean over;

  public JobExit(Thread main, IntConsumer elsewhere) {
    this.main = main;
    this.elsewhere = elsewhere;
  }

  static JobExit ofNoJob() {
    return new JobExit(Thread.currentThread(), code -> {});
  }

  void leave(int code, boolean halt) {
    boolean onMain = Thread.currentThread().equals(main);
    if (counts(code, halt, onMain) && !onMain) {
      if (!halt) {
        runHooks();
      }
      elsewhere.accept(code);
    }
    throw new ToolExit(code);
  }

  private boolean counts(int code, boolean halt, boolean onMain) {
    lock.lock();
    try {
      boolean haltsAnExit = halt && !onMain;
      if (over || (requested.isPresent() && !haltsAnExit)) {
        return false;
      }
      requested = OptionalInt.of(code);
      halted = halt;
      leftByMain = onMain;
      return true;
    } finally {
      lock.unlock();
    }
  }

  void addHook(Thread hook) {
    lock.lock();
    try {
      if (hooks.contains(hook)) {
        throw new IllegalArgumentException("Hook previously registered");
      }
      hooks.add(hook);
    } finally {
      lock.unlock();
    }
  }

  boolean removeHook(Thread hook) {
    lock.lock();
    try {
      return hooks.remove(hook);
    } finally {
      lock.unlock();
    }
  }

  public int finish(int returned) {
    if (!isHalted()) {
      runHooks();
    }
    lock.lock();
    try {
      over = true;
      return requested.orElse(returned);
    } finally {
      lock.unlock();
    }
  }

  public boolean isLeftByMain() {
    lock.lock();
    try {
      return leftByMain;
    } finally {
      lock.unlock();
    }
  }

  private boolean isHalted() {
    lock.lock();
    try {
      return halted;
    } finally {
      lock.unlock();
    }
  }

  private List<Thread> startedHooks() {
    lock.lock();
    try {
      if (!hooksStarted) {
        hooksStarted = true;
        hooks.forEach(Thread::start);
      }
      return List.copyOf(hooks);
    } finally {
      lock.unlock();
    }
  }

  private void runHooks() {
    for (Thread hook : startedHooks()) {
      try {
        hook.join();
      } catch (InterruptedException interrupted) {
        Thread.currentThread().interrupt();
      }
    }
  }

  public static final class ToolExit extends Error {
    private static final long serialVersionUID = 1L;
    private final int code;

    ToolExit(int code) {
      super("exit " + code, null, false, false);
      this.code = code;
    }

    public int code() {
      return code;
    }
  }
}
