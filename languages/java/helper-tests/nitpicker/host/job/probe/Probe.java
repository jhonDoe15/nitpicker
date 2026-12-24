package nitpicker.host.job.probe;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.function.BiConsumer;
import java.util.function.Consumer;
import java.util.function.IntConsumer;
import java.util.function.Predicate;

public final class Probe {
  private static final AtomicInteger RUNS = new AtomicInteger();

  private static final long LONGEST_WAIT_NANOS = TimeUnit.SECONDS.toNanos(20);
  private static final long AFTER_MAIN_MILLIS = 200;

  private Probe() {}

  public static void main(String[] args) throws InterruptedException {
    int runs = RUNS.incrementAndGet();
    switch (args[0]) {
      case "say" -> print(args[1]);
      case "wait" -> {
        long deadline = System.nanoTime() + LONGEST_WAIT_NANOS;
        while (!Files.exists(Path.of(args[1])) && System.nanoTime() < deadline) {
          Thread.onSpinWait();
        }
      }
      case "runs" -> print(runs);
      case "properties" ->
          print(System.getProperty("user.dir") + " " + System.getProperty("sun.java.command"));
      case "leak-property" -> System.setProperty("probe.leak", "left");
      case "error-stream" -> System.err.println("problem");
      case "exit" -> System.exit(Integer.parseInt(args[1]));
      case "runtime-exit" -> Runtime.getRuntime().exit(4);
      case "exit-reference" -> {
        IntConsumer leave = System::exit;
        leave.accept(3);
      }
      case "runtime-references" -> leaveByReference(Runtime.getRuntime());
      case "runtime-reference-unbound" -> {
        BiConsumer<Runtime, Integer> leave = Runtime::exit;
        leave.accept(Runtime.getRuntime(), 2);
      }
      case "exit-beside-thread" -> {
        startPlainThread(Probe::waitForever);
        System.exit(6);
      }
      case "exit-stops-thread" -> {
        Thread worker = new Thread(Probe::waitForever);
        worker.start();
        Runtime.getRuntime().addShutdownHook(new Thread(worker::interrupt));
        System.exit(6);
      }
      case "exit-twice" -> {
        Thread worker =
            new Thread(
                () -> {
                  waitForever();
                  System.exit(1);
                });
        worker.start();
        Runtime.getRuntime().addShutdownHook(new Thread(worker::interrupt));
        System.exit(3);
      }
      case "halt-in-hook" -> {
        Runtime.getRuntime().addShutdownHook(new Thread(() -> Runtime.getRuntime().halt(5)));
        System.exit(3);
      }
      case "thread-throws" -> {
        Thread worker =
            new Thread(
                () -> {
                  throw new IllegalStateException("boom");
                },
                "worker");
        worker.start();
      }
      case "print-after-exit" -> {
        Thread main = Thread.currentThread();
        startPlainThread(() -> printAfter(main));
        System.exit(6);
      }
      case "throw" -> throw new IllegalStateException("boom");
      case "hook" -> {
        Thread removed = new Thread(() -> print("removed hook ran"));
        Runtime.getRuntime().addShutdownHook(removed);
        Runtime.getRuntime().addShutdownHook(new Thread(() -> print("hook ran")));
        print(Runtime.getRuntime().removeShutdownHook(removed));
      }
      case "halt" -> {
        Runtime.getRuntime().addShutdownHook(new Thread(() -> print("hook ran")));
        Runtime.getRuntime().halt(9);
      }
      case "thread" -> {
        Thread main = Thread.currentThread();
        startPlainThread(() -> printAfter(main));
      }
      case "daemon" -> {
        Thread daemon = new Thread(Probe::waitForever);
        daemon.setDaemon(true);
        daemon.start();
      }
      case "exit-elsewhere" -> elsewhere(() -> System.exit(7));
      case "halt-elsewhere" -> {
        Runtime.getRuntime().addShutdownHook(new Thread(() -> print("hook ran")));
        elsewhere(() -> Runtime.getRuntime().halt(8));
      }
      default -> throw new IllegalArgumentException(args[0]);
    }
  }

  private static void startPlainThread(Runnable task) {
    new Thread(task).start();
  }

  private static void leaveByReference(Runtime runtime) {
    Consumer<Thread> add = runtime::addShutdownHook;
    Predicate<Thread> remove = runtime::removeShutdownHook;
    IntConsumer halt = runtime::halt;
    Thread hook = new Thread(() -> print("hook ran"));
    add.accept(hook);
    print(remove.test(hook));
    halt.accept(9);
  }

  private static void elsewhere(Runnable leave) throws InterruptedException {
    Thread thread =
        new Thread(
            () -> {
              try {
                leave.run();
              } catch (Error expected) {
                print("stopped");
              }
            });
    thread.start();
    thread.join();
  }

  private static void printAfter(Thread main) {
    try {
      main.join();
      if (!new CountDownLatch(1).await(AFTER_MAIN_MILLIS, TimeUnit.MILLISECONDS)) {
        print("late");
      }
    } catch (InterruptedException stopped) {
      Thread.currentThread().interrupt();
    }
  }

  private static void waitForever() {
    try {
      new CountDownLatch(1).await();
    } catch (InterruptedException stopped) {
      Thread.currentThread().interrupt();
    }
  }

  private static void print(Object value) {
    System.out.println(value);
  }
}
