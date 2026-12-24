package shop.timeouts;

import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.Executor;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

public final class Events {
  private final Executor executor;
  private final CompletableFuture<String> opened = new CompletableFuture<>();

  public Events(Executor executor) {
    this.executor = executor;
  }

  public boolean awaitOpened() throws InterruptedException, ExecutionException {
    try {
      opened.get(1, TimeUnit.SECONDS);
      return true;
    } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
      return false;
    }
  }

  public String awaitAnswer(Bus bus) throws InterruptedException, ExecutionException {
    CompletableFuture<String> answer = bus.subscribe();
    try {
      return answer.get(1, TimeUnit.SECONDS);
    } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
      answer.thenAccept(bus::unsubscribe);
      return "none";
    }
  }

  public boolean awaitAll(List<CompletableFuture<String>> parts)
      throws InterruptedException, ExecutionException {
    CompletableFuture<Void> all = CompletableFuture.allOf(parts.toArray(new CompletableFuture<?>[0]));
    try {
      all.get(1, TimeUnit.SECONDS);
      return true;
    } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
      return false;
    }
  }

  public String completedByHand(Bus bus) throws InterruptedException, ExecutionException {
    CompletableFuture<String> name = new CompletableFuture<>(); // violation: FutureWithoutException
    executor.execute(() -> name.complete(bus.name()));
    try {
      return name.get(1, TimeUnit.SECONDS);
    } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
      return "unnamed";
    }
  }

  public String ofTheCaller(Future<String> given) throws InterruptedException, ExecutionException {
    try {
      return given.get(1, TimeUnit.SECONDS);
    } catch (TimeoutException e) { // violation: CatchOnlyLogsOrReturnsDefault
      return "none";
    }
  }

  public interface Bus {
    CompletableFuture<String> subscribe();

    void unsubscribe(String subscription);

    String name();
  }
}
