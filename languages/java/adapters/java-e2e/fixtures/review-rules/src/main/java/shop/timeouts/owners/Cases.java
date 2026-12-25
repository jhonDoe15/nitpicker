package shop.timeouts.owners;

import java.util.concurrent.Callable;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

public final class Cases {
  private final ExecutorService pool;

  public Cases(ExecutorService pool) {
    this.pool = pool;
  }

  public String answerOrWork(int kind, Bus bus, Callable<String> work)
      throws InterruptedException, ExecutionException {
    if (kind == 0) {
      Future<String> next;
      next = pool.submit(work);
      return next.isDone() ? "done" : "running";
    }
    switch (kind) {
      case 1:
        CompletableFuture<String> next = bus.subscribe();
        try {
          return next.get(1, TimeUnit.SECONDS);
        } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
          return "none";
        }
      default:
        return "";
    }
  }

  public String startedInACase(int kind, Callable<String> work)
      throws InterruptedException, ExecutionException {
    switch (kind) {
      case 1:
        Future<String> future;
        future = pool.submit(work);
        try {
          return future.get(1, TimeUnit.SECONDS); // violation: timeout-abandons-operation
        } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
          return "late";
        }
      default:
        return "";
    }
  }

  public interface Bus {
    CompletableFuture<String> subscribe();
  }
}
