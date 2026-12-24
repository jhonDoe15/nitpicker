package shop.timeouts.owners;

import java.util.concurrent.Callable;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

public final class Callers {
  private final ExecutorService pool;

  public Callers(ExecutorService pool) {
    this.pool = pool;
  }

  public String endsItsPool(Callable<String> work) throws InterruptedException, ExecutionException {
    ExecutorService own = Executors.newSingleThreadExecutor();
    try {
      return whenThePoolEnds(own.submit(work));
    } finally {
      own.shutdownNow();
    }
  }

  private static String whenThePoolEnds(Future<String> future)
      throws InterruptedException, ExecutionException {
    try {
      return future.get(1, TimeUnit.SECONDS);
    } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
      return "late";
    }
  }

  public String letsItFinish(Callable<String> work)
      throws InterruptedException, ExecutionException {
    Future<String> future = pool.submit(work);
    try {
      return whenItRunsOn(future);
    } finally {
      future.cancel(false);
    }
  }

  private static String whenItRunsOn(Future<String> future)
      throws InterruptedException, ExecutionException {
    try {
      return future.get(1, TimeUnit.SECONDS); // violation: timeout-abandons-operation
    } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
      return "late";
    }
  }
}
