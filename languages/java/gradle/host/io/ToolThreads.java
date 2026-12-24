package nitpicker.host.io;

import java.util.concurrent.ForkJoinPool;
import java.util.concurrent.ForkJoinWorkerThread;
import java.util.concurrent.atomic.AtomicReference;

public final class ToolThreads implements ForkJoinPool.ForkJoinWorkerThreadFactory {
  public static final String FACTORY_PROPERTY =
      "java.util.concurrent.ForkJoinPool.common.threadFactory";
  private static final AtomicReference<ClassLoader> CURRENT =
      new AtomicReference<>(ClassLoader.getSystemClassLoader());

  public static void use(ClassLoader loader) {
    CURRENT.set(loader);
  }

  public static void reset() {
    CURRENT.set(ClassLoader.getSystemClassLoader());
  }

  public static void install() {
    System.setProperty(FACTORY_PROPERTY, ToolThreads.class.getName());
  }

  @Override
  public ForkJoinWorkerThread newThread(ForkJoinPool pool) {
    ForkJoinWorkerThread thread = ForkJoinPool.defaultForkJoinWorkerThreadFactory.newThread(pool);
    thread.setContextClassLoader(CURRENT.get());
    return thread;
  }
}
