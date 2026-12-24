package shop.timeouts;

import java.util.concurrent.Callable;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.function.Supplier;

public final class Stopped {
  private final ExecutorService pool;
  private Future<String> running;

  public Stopped(ExecutorService pool) {
    this.pool = pool;
  }

  public String throughAGetter(Run run) throws InterruptedException, ExecutionException {
    try {
      return run.future().get(1, TimeUnit.SECONDS);
    } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
      run.future().cancel(true);
      return "late";
    }
  }

  public String byItsThread(Supplier<String> work) throws InterruptedException, ExecutionException {
    CompletableFuture<String> answer = new CompletableFuture<>(); // violation: FutureWithoutException
    Thread worker = Thread.ofVirtual().start(() -> answer.complete(work.get()));
    try {
      return answer.get(1, TimeUnit.SECONDS);
    } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
      worker.interrupt();
      return "late";
    }
  }

  public String withItsPool(Supplier<String> work) {
    ExecutorService own = Executors.newSingleThreadExecutor();
    try {
      return CompletableFuture.supplyAsync(work, own).orTimeout(1, TimeUnit.SECONDS).join();
    } catch (CompletionException e) { // violation: CatchOnlyLogsOrReturnsDefault
      return "late";
    } finally {
      own.shutdownNow();
    }
  }

  public String byAnotherMethod(Callable<String> work)
      throws InterruptedException, ExecutionException {
    this.running = pool.submit(work);
    try {
      return running.get(1, TimeUnit.SECONDS);
    } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
      return "late";
    }
  }

  public void stop() {
    running.cancel(true);
  }

  public String byAnotherOwner(Callable<String> work, Owner owner)
      throws InterruptedException, ExecutionException {
    Future<String> future = pool.submit(work);
    owner.keep(future);
    try {
      return future.get(1, TimeUnit.SECONDS);
    } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
      return "still running";
    }
  }

  public record Run(Future<String> future) {}

  public interface Owner {
    void keep(Future<String> future);
  }
}
