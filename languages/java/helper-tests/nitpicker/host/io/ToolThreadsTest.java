package nitpicker.host.io;

import static org.junit.jupiter.api.Assertions.assertSame;

import java.net.URL;
import java.net.URLClassLoader;
import java.util.concurrent.ForkJoinPool;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;

class ToolThreadsTest {
  private final ClassLoader loader = new URLClassLoader(new URL[0]);

  @AfterEach
  void endTheJob() {
    ToolThreads.reset();
  }

  @Test
  void startsPoolThreadsWithTheLoaderOfTheRunningTool() {
    ToolThreads.use(loader);

    assertSame(loader, contextLoader());
  }

  @Test
  void goesBackToTheLoaderOfTheJvmAfterATool() {
    ToolThreads.use(loader);
    ToolThreads.reset();

    assertSame(ClassLoader.getSystemClassLoader(), contextLoader());
  }

  private static ClassLoader contextLoader() {
    ForkJoinPool pool = new ForkJoinPool(1, new ToolThreads(), null, false);
    try {
      return pool.submit(() -> Thread.currentThread().getContextClassLoader()).join();
    } finally {
      pool.shutdown();
    }
  }
}
