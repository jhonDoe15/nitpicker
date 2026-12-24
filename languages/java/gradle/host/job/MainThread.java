package nitpicker.host.job;

import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.function.IntConsumer;
import nitpicker.host.exchange.JobRequest;
import nitpicker.host.load.Exit;
import nitpicker.host.load.JobExit;

final class MainThread {
  private static final int SPARE_THREADS = 8;
  private static final long EXIT_GRACE_NANOS = TimeUnit.SECONDS.toNanos(1);

  private final ThreadGroup group = new JobThreads();
  private final AtomicInteger returned = new AtomicInteger();
  private final Thread thread;
  private final JobExit exit;

  MainThread(ClassLoader loader, JobRequest request, IntConsumer elsewhere) {
    thread = new Thread(group, () -> returned.set(invoke(loader, request)), "main", 0);
    thread.setDaemon(false);
    thread.setContextClassLoader(loader);
    exit = new JobExit(thread, elsewhere);
  }

  int run() {
    Exit.begin(exit);
    thread.start();
    try {
      thread.join();
      if (!exit.isLeftByMain()) {
        awaitLastThread();
      }
    } catch (InterruptedException interrupted) {
      Thread.currentThread().interrupt();
    }
    return exit.finish(returned.get());
  }

  boolean endsInTime() {
    long deadline = System.nanoTime() + EXIT_GRACE_NANOS;
    List<Thread> left = unfinished();
    try {
      while (!left.isEmpty() && System.nanoTime() < deadline) {
        TimeUnit.NANOSECONDS.timedJoin(left.get(0), deadline - System.nanoTime());
        left = unfinished();
      }
    } catch (InterruptedException interrupted) {
      Thread.currentThread().interrupt();
    }
    return left.isEmpty();
  }

  private void awaitLastThread() throws InterruptedException {
    List<Thread> left = unfinished();
    while (!left.isEmpty()) {
      left.get(0).join();
      left = unfinished();
    }
  }

  private List<Thread> unfinished() {
    Thread[] threads = new Thread[group.activeCount() + SPARE_THREADS];
    int count = group.enumerate(threads, true);
    return Arrays.stream(threads, 0, count).filter(candidate -> !candidate.isDaemon()).toList();
  }

  private static int invoke(ClassLoader loader, JobRequest request) {
    try {
      Class<?> type = Class.forName(request.target(), true, loader);
      Method method = type.getMethod("main", String[].class);
      method.invoke(null, (Object) request.arguments().toArray(String[]::new));
      return 0;
    } catch (ClassNotFoundException | NoSuchMethodException missing) {
      System.err.println("Error: Could not find or load main class " + request.target());
      return 1;
    } catch (InvocationTargetException failed) {
      return report(failed.getTargetException());
    } catch (Throwable other) {
      return report(other);
    }
  }

  private static int report(Throwable failure) {
    if (failure instanceof JobExit.ToolExit exit) {
      return exit.code();
    }
    System.err.print("Exception in thread \"main\" ");
    failure.printStackTrace(System.err);
    return 1;
  }

  private static final class JobThreads extends ThreadGroup {
    JobThreads() {
      super("tool-job");
    }

    @Override
    public void uncaughtException(Thread thread, Throwable failure) {
      if (!(failure instanceof JobExit.ToolExit)) {
        super.uncaughtException(thread, failure);
      }
    }
  }
}
