package e;

import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Future;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;

class Futures {
  interface Callback<R> {
    void completed(R result);
    void failed(Exception failure);
  }

  interface Client {
    Future<String> execute(String request, Callback<String> callback);
  }

  void guarded(ExecutorService pool, CompletableFuture<String> target) {
    pool.submit(() -> {
      try {
        target.complete(work());
      } catch (Throwable t) {
        target.completeExceptionally(t);
      }
    });
  }

  void scheduled(ScheduledExecutorService timer) {
    timer.scheduleAtFixedRate(() -> {
      try {
        work();
      } catch (Exception e) {
        System.err.println(e);
      }
    }, 0, 60, TimeUnit.SECONDS);
  }

  void narrow(ExecutorService pool) {
    pool.submit(() -> {
      try {
        work();
      } catch (IllegalStateException e) {
        System.err.println(e);
      }
    });
  }

  void rethrows(ExecutorService pool) {
    pool.submit(() -> {
      try {
        work();
      } catch (Exception e) {
        throw new IllegalStateException(e);
      }
    });
  }

  void prepared(ScheduledExecutorService timer) {
    timer.scheduleAtFixedRate(() -> {
      work();
      try {
        work();
      } catch (Exception e) {
        System.err.println(e);
      }
    }, 0, 60, TimeUnit.SECONDS);
  }

  void retries(ExecutorService pool) {
    pool.submit(() -> {
      try {
        work();
      } catch (Exception e) {
        work();
      }
    });
  }

  void callback(Client client) {
    client.execute("req", new Callback<String>() {
      public void completed(String result) {}
      public void failed(Exception failure) { System.err.println(failure); }
    });
  }

  void completes(CompletableFuture<String> future) {
    future.whenComplete((value, failure) -> System.err.println(failure));
  }

  void ignoresFailure(CompletableFuture<String> future) {
    future.whenComplete((value, failure) -> System.err.println(value));
  }

  void accepts(CompletableFuture<String> future) {
    future.thenAccept(value -> System.err.println(value));
  }

  static String work() { return ""; }
}
