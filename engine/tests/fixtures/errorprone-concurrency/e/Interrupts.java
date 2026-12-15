package e;

import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.function.Consumer;

class Interrupts {
  interface Promise<V> extends Future<V> {
    void onRedeem(Consumer<Promise<V>> action);
  }

  private volatile boolean running = true;
  private final AtomicBoolean stopping = new AtomicBoolean();

  Object declared(Future<Object> f) throws Exception {
    return f.get();
  }

  void oneShot(Future<Object> f) {
    try {
      f.get();
    } catch (Exception e) {
    }
  }

  void stopsPool(ExecutorService pool) {
    try {
      pool.awaitTermination(1, TimeUnit.SECONDS);
    } catch (Exception e) {
      pool.shutdownNow();
    }
  }

  void forwards(Promise<String> promise, CompletableFuture<String> target) {
    promise.onRedeem(done -> {
      try {
        target.complete(done.get());
      } catch (Exception e) {
        target.completeExceptionally(e);
      }
    });
  }

  void waitsOnOther(Promise<String> promise, Future<String> other, CompletableFuture<String> target) {
    promise.onRedeem(done -> {
      try {
        target.complete(other.get());
      } catch (Exception e) {
        target.completeExceptionally(e);
      }
    });
  }

  void flagLoop() {
    while (running) {
      try {
        Thread.sleep(10);
      } catch (Exception e) {
      }
    }
  }

  void atomicLoop() {
    while (!stopping.get()) {
      try {
        Thread.sleep(10);
      } catch (Exception e) {
      }
    }
  }

  void interruptLoop() {
    while (!Thread.currentThread().isInterrupted()) {
      try {
        Thread.sleep(10);
      } catch (Exception e) {
      }
    }
  }

  void endless() {
    while (true) {
      try {
        Thread.sleep(10);
      } catch (Exception e) {
      }
    }
  }

  void items(List<Future<Object>> all) {
    for (Future<Object> f : all) {
      try {
        f.get();
      } catch (Exception e) {
      }
    }
  }

  void localFlag() {
    boolean running = true;
    while (running) {
      try {
        Thread.sleep(10);
      } catch (Exception e) {
      }
    }
  }

  interface Order {
    void cancel(boolean refund);
  }

  void cancelsOrder(Order order) {
    try {
      Thread.sleep(10);
    } catch (Exception e) {
      order.cancel(true);
    }
  }

  static class Worker extends Thread {
    public void run() {
      try {
        while (true) {
          Thread.sleep(10);
        }
      } catch (Exception e) {
      }
    }
  }

  static class Looper implements Runnable {
    public void run() {
      try {
        while (true) {
          Thread.sleep(10);
        }
      } catch (Exception e) {
      }
    }
  }

  static class Napper extends Thread {
    public void run() {
      try {
        Thread.sleep(10);
      } catch (Exception e) {
      }
    }
  }
}
