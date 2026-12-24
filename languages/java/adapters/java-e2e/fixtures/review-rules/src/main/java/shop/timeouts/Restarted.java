package shop.timeouts;

import java.util.concurrent.Callable;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

public final class Restarted {
  private final ExecutorService pool;
  private Future<String> attempt;

  public Restarted(ExecutorService pool) {
    this.pool = pool;
  }

  public String startsAgainInAnotherMethod(Callable<String> work, Runnable late)
      throws InterruptedException, ExecutionException {
    while (true) {
      restart(work);
      try {
        return attempt.get(1, TimeUnit.SECONDS); // violation: timeout-abandons-operation
      } catch (TimeoutException e) {
        late.run();
      }
    }
  }

  private void restart(Callable<String> work) {
    attempt = pool.submit(work);
  }

  public String givesUpAfterThreeWaits(Callable<String> work, Runnable late)
      throws InterruptedException, ExecutionException {
    Future<String> future = pool.submit(work);
    for (int wait = 0; wait < 3; wait++) {
      try {
        return future.get(1, TimeUnit.SECONDS); // violation: timeout-abandons-operation
      } catch (TimeoutException e) {
        late.run();
      }
    }
    return "late";
  }

  @SuppressWarnings("unchecked")
  public String startedBehindACast(Runnable work) throws InterruptedException, ExecutionException {
    Future<String> future = (Future<String>) pool.submit(work);
    try {
      return future.get(1, TimeUnit.SECONDS); // violation: timeout-abandons-operation
    } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
      return "late";
    }
  }

  public static final class Queue {
    public void drop(Future<String> attempt) {
      attempt.cancel(true);
    }
  }
}
