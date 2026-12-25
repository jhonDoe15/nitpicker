package shop.timeouts.owners;

import java.util.List;
import java.util.concurrent.Callable;
import java.util.concurrent.CompletionException;
import java.util.concurrent.CompletionService;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorCompletionService;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.function.Function;

public final class Holders {
  private static final ExecutorService POOL = Executors.newCachedThreadPool(); // violation: ClassLoadEffect, UnboundedThreadPool
  private volatile Future<String> running;

  private final Function<Callable<String>, String> cancelsInAField =
      work -> {
        Future<String> future = POOL.submit(work);
        try {
          return future.get(1, TimeUnit.SECONDS);
        } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
          future.cancel(true);
          return "late";
        } catch (InterruptedException | ExecutionException e) {
          throw new CompletionException(e);
        }
      };

  private final Function<Callable<String>, String> abandonsInAField =
      work -> {
        Future<String> future = POOL.submit(work);
        try {
          return future.get(1, TimeUnit.SECONDS); // violation: timeout-abandons-operation
        } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
          return "late";
        } catch (InterruptedException | ExecutionException e) {
          throw new CompletionException(e);
        }
      };

  public List<String> both(Callable<String> work) {
    return List.of(cancelsInAField.apply(work), abandonsInAField.apply(work));
  }

  public String stoppedThroughACopy(Callable<String> work)
      throws InterruptedException, ExecutionException {
    running = POOL.submit(work);
    try {
      return running.get(1, TimeUnit.SECONDS);
    } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
      return "late";
    }
  }

  public void stop() {
    Future<String> current = running;
    if (current != null) {
      current.cancel(true);
    }
  }

  public String stoppedBehindACompletionService(Callable<String> work)
      throws InterruptedException, ExecutionException {
    ExecutorService own = Executors.newSingleThreadExecutor();
    CompletionService<String> finished = new ExecutorCompletionService<>(own);
    Future<String> future = finished.submit(work);
    try {
      return future.get(1, TimeUnit.SECONDS);
    } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
      return "late";
    } finally {
      own.shutdownNow();
    }
  }

  public Late handedToARecord(Callable<String> work)
      throws InterruptedException, ExecutionException {
    Future<String> future = POOL.submit(work);
    try {
      return new Late(null, future.get(1, TimeUnit.SECONDS));
    } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
      return new Late(future, "late");
    }
  }

  public record Late(Future<String> future, String text) {}

  public record Eager(String text) {
    public Eager {
      Future<String> future = POOL.submit(() -> "ready");
      try {
        text = future.get(1, TimeUnit.SECONDS);
      } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
        future.cancel(true);
        text = "late";
      } catch (InterruptedException | ExecutionException e) {
        throw new CompletionException(e);
      }
    }
  }
}
