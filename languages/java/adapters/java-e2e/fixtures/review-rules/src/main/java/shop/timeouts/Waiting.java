package shop.timeouts;

import java.util.concurrent.Callable;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.function.BooleanSupplier;

public final class Waiting {
  private final ExecutorService pool;

  public Waiting(ExecutorService pool) {
    this.pool = pool;
  }

  public String looksAtAFlagNowAndThen(Callable<String> work, BooleanSupplier cancelled)
      throws InterruptedException, ExecutionException {
    Future<String> future = pool.submit(work);
    while (true) {
      if (cancelled.getAsBoolean()) {
        future.cancel(false);
        return "cancelled";
      }
      try {
        return future.get(50, TimeUnit.MILLISECONDS);
      } catch (TimeoutException e) {
        Thread.onSpinWait();
      }
    }
  }

  public String reportsWhileItWaits(Callable<String> work, Runnable stillRunning)
      throws InterruptedException, ExecutionException {
    Future<String> future = pool.submit(work);
    String answer = null;
    do {
      try {
        answer = future.get(1, TimeUnit.SECONDS);
      } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
        stillRunning.run();
      }
    } while (answer == null);
    return answer;
  }

  public String leavesTheLoop(Callable<String> work)
      throws InterruptedException, ExecutionException {
    Future<String> future = pool.submit(work);
    while (true) {
      try {
        return future.get(1, TimeUnit.SECONDS); // violation: timeout-abandons-operation
      } catch (TimeoutException e) {
        return "late";
      }
    }
  }
}
