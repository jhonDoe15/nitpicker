package shop.timeouts;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.Callable;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.FutureTask;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

public final class Ended {
  private final ExecutorService pool;
  private final CompletableFuture<String> opened;
  private Thread worker;

  public Ended(ExecutorService pool, CompletableFuture<String> opened) {
    this.pool = pool;
    this.opened = opened;
  }

  public String byAMethodThatGetsThePool(Callable<String> work)
      throws InterruptedException, ExecutionException {
    ExecutorService own = Executors.newSingleThreadExecutor();
    return orStop(own.submit(work), own);
  }

  private static String orStop(Future<String> future, ExecutorService given)
      throws InterruptedException, ExecutionException {
    try {
      return future.get(1, TimeUnit.SECONDS);
    } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
      given.shutdownNow();
      return "late";
    }
  }

  public String byTheThreadInAField(Callable<String> work)
      throws InterruptedException, ExecutionException {
    FutureTask<String> task = new FutureTask<>(work);
    worker = new Thread(task);
    worker.start();
    try {
      return task.get(1, TimeUnit.SECONDS);
    } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
      worker.interrupt();
      return "late";
    }
  }

  public String byClosingItsPool(Callable<String> work)
      throws InterruptedException, ExecutionException {
    try (ExecutorService own = Executors.newVirtualThreadPerTaskExecutor()) {
      Future<String> future = own.submit(work);
      try {
        return future.get(1, TimeUnit.SECONDS);
      } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
        return "late";
      }
    }
  }

  public void byALaterLoop(Callable<String> work)
      throws InterruptedException, ExecutionException {
    List<Future<String>> futures = new ArrayList<>();
    futures.add(pool.submit(work));
    for (Future<String> future : futures) {
      try {
        future.get(1, TimeUnit.SECONDS);
      } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
        Thread.onSpinWait();
      }
    }
    for (Future<String> left : futures) {
      left.cancel(true);
    }
  }

  public String byWaitingOnce(Callable<String> work, Runnable stillRunning)
      throws InterruptedException, ExecutionException {
    Future<String> future = pool.submit(work);
    try {
      return future.get(1, TimeUnit.SECONDS);
    } catch (TimeoutException e) {
      stillRunning.run();
      return future.get(); // violation: UnboundedWait
    }
  }

  public String anEventNamedLikeATask() throws InterruptedException, ExecutionException {
    try {
      return opened.get(1, TimeUnit.SECONDS);
    } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
      return "not open yet";
    }
  }

  public String aTaskNamedLikeTheEvent(Callable<String> work)
      throws InterruptedException, ExecutionException {
    Future<String> opened = pool.submit(work);
    return opened.get(); // violation: UnboundedWait
  }
}
