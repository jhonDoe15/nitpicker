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

  public JobExit(Thread main, IntConsumer elsewhere) {
    this.main = main;
    this.elsewhere = elsewhere;
  }

  static JobExit ofNoJob() {
    return new JobExit(Thread.currentThread(), code -> {});
  }

  void leave(int code, boolean halt) {
    lock.lock();
    try {
      if (requested.isEmpty()) {
        requested = OptionalInt.of(code);
        halted = halt;
      }
    } finally {
      lock.unlock();
    }
    if (!Thread.currentThread().equals(main)) {
      if (!halt) {
        runHooks();
      }
      elsewhere.accept(code);
    }
    throw new ToolExit(code);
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
      return requested.orElse(returned);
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

  private List<Thread> registeredHooks() {
    lock.lock();
    try {
      return List.copyOf(hooks);
    } finally {
      lock.unlock();
    }
  }

  private void runHooks() {
    List<Thread> started = registeredHooks();
    started.forEach(Thread::start);
    for (Thread hook : started) {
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
