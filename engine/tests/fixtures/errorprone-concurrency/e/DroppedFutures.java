package e;

import java.util.concurrent.Callable;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Future;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;

class DroppedFutures {
  interface Retort<R> {
    void completed(R result);
    void failed(Exception failure);
  }

  interface Courier {
    Future<String> execute(String request, Retort<String> callback);
  }

  void shielded(ExecutorService galley, CompletableFuture<String> basin) {
    galley.submit(() -> {
      try {
        basin.complete(chore());
      } catch (Throwable t) {
        basin.completeExceptionally(t);
      }
    });
  }

  void stage(CompletableFuture<String> earlier) {
    earlier.thenAccept(value -> {
      try {
        chore();
      } catch (Throwable t) {
        System.err.println(t);
      }
    });
  }

  void scheduled(ScheduledExecutorService clock) {
    clock.scheduleAtFixedRate(() -> {
      try {
        chore();
      } catch (Exception e) {
        System.err.println(e);
      }
    }, 0, 60, TimeUnit.SECONDS);
  }

  void narrow(ExecutorService galley) {
    galley.submit(() -> {
      try {
        chore();
      } catch (IllegalStateException e) {
        System.err.println(e);
      }
    });
  }

  void rethrows(ExecutorService galley) {
    galley.submit(() -> {
      try {
        chore();
      } catch (Exception e) {
        throw new IllegalStateException(e);
      }
    });
  }

  void prepared(ScheduledExecutorService clock) {
    clock.scheduleAtFixedRate(() -> {
      chore();
      try {
        chore();
      } catch (Exception e) {
        System.err.println(e);
      }
    }, 0, 60, TimeUnit.SECONDS);
  }

  void retries(ExecutorService galley) {
    galley.submit(() -> {
      try {
        chore();
      } catch (Exception e) {
        chore();
      }
    });
  }

  void callback(Courier courier) {
    courier.execute("quill", new Retort<String>() {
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

  void shieldedClass(ExecutorService galley) {
    galley.submit(new Callable<String>() {
      public String call() {
        try {
          return chore();
        } catch (Exception e) {
          System.err.println(e);
          return null;
        }
      }
    });
  }

  void bareClass(ExecutorService galley) {
    galley.submit(new Callable<String>() {
      public String call() {
        chore();
        return chore();
      }
    });
  }

  static String chore() { return ""; }
}
