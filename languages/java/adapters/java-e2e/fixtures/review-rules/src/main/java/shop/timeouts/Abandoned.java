package shop.timeouts;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.Callable;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Future;
import java.util.concurrent.FutureTask;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

public final class Abandoned {
  private final ExecutorService pool;
  private Future<String> running;

  public Abandoned(ExecutorService pool) {
    this.pool = pool;
  }

  public String startedInPlace(Callable<String> work)
      throws InterruptedException, ExecutionException {
    try {
      return pool.submit(work).get(1, TimeUnit.SECONDS); // violation: timeout-abandons-operation
    } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
      return "late";
    }
  }

  public String startedAfterTheDeclaration(Callable<String> work)
      throws InterruptedException, ExecutionException {
    Future<String> future;
    future = pool.submit(work);
    try {
      return future.get(1, TimeUnit.SECONDS); // violation: timeout-abandons-operation
    } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
      return "late";
    }
  }

  public String startedByTheCaller(Callable<String> work)
      throws InterruptedException, ExecutionException {
    Future<String> future = pool.submit(work);
    return quietly(future, "late");
  }

  private String quietly(Future<String> future, String late)
      throws InterruptedException, ExecutionException {
    try {
      return future.get(1, TimeUnit.SECONDS); // violation: timeout-abandons-operation
    } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
      return late;
    }
  }

  public String keptInAField(Callable<String> work)
      throws InterruptedException, ExecutionException {
    this.running = pool.submit(work);
    try {
      return running.get(1, TimeUnit.SECONDS); // violation: timeout-abandons-operation
    } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
      return "late";
    }
  }

  public List<String> eachOfAList(List<Callable<String>> work)
      throws InterruptedException, ExecutionException {
    List<Future<String>> futures = new ArrayList<>();
    for (Callable<String> one : work) {
      futures.add(pool.submit(one));
    }
    List<String> answers = new ArrayList<>();
    for (Future<String> future : futures) {
      try {
        answers.add(future.get(1, TimeUnit.SECONDS)); // violation: timeout-abandons-operation
      } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
        answers.add("late");
      }
    }
    return answers;
  }

  public String startedAgainOnEachTry(Callable<String> work)
      throws InterruptedException, ExecutionException {
    for (int attempt = 0; attempt < 3; attempt++) {
      Future<String> future = pool.submit(work);
      try {
        return future.get(1, TimeUnit.SECONDS); // violation: timeout-abandons-operation
      } catch (TimeoutException e) {
        Thread.onSpinWait();
      }
    }
    return "late";
  }

  public String aTaskOfItsOwn(Callable<String> work)
      throws InterruptedException, ExecutionException {
    FutureTask<String> task = new FutureTask<>(work);
    pool.execute(task);
    try {
      return task.get(1, TimeUnit.SECONDS); // violation: timeout-abandons-operation
    } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
      return "late";
    }
  }

  public CompletableFuture<String> withAnotherPool(Callable<String> work, ExecutorService other) {
    CompletableFuture<String> answer = CompletableFuture.supplyAsync(() -> call(work), pool);
    other.shutdownNow();
    return answer.orTimeout(1, TimeUnit.SECONDS); // violation: timeout-abandons-operation
  }

  private static String call(Callable<String> work) {
    try {
      return work.call();
    } catch (Exception e) {
      throw new IllegalStateException(e);
    }
  }
}
