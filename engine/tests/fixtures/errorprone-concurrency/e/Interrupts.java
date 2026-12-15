package e;

import java.util.List;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.function.Consumer;

/** Harmless catches next to the real defect each looks like; the real ones say "reported". */
class Interrupts {
  interface Pledge<V> extends Future<V> {
    void whenSettled(Consumer<Pledge<V>> action);
  }

  interface Chit extends AutoCloseable {
    void close();
  }

  interface Chits {
    Chit acquire() throws InterruptedException;
  }

  private volatile boolean alive = true;
  private final AtomicBoolean halting = new AtomicBoolean();

  Object declared(Future<Object> f) throws Exception {
    return f.get();
  }

  void oneShot(Future<Object> f) {
    try {
      f.get();
    } catch (Exception e) { // reported
    }
  }

  void stopsPool(ExecutorService galley) {
    try {
      galley.awaitTermination(1, TimeUnit.SECONDS);
    } catch (Exception e) {
      galley.shutdownNow();
    }
  }

  String cancelsOnTimeoutOnly(Future<String> job) {
    try {
      return job.get(5, TimeUnit.SECONDS);
    } catch (Exception e) { // reported: the interrupt path cancels nothing
      if (e instanceof TimeoutException) {
        job.cancel(true);
      }
      return null;
    }
  }

  void cancelsChildInInterruptLoop(ExecutorService galley) {
    while (!Thread.currentThread().isInterrupted()) {
      Future<?> offspring = galley.submit(() -> {});
      try {
        offspring.get();
      } catch (Exception e) { // reported: cancelling the child leaves the loop spinning
        offspring.cancel(true);
      }
    }
  }

  void forwards(Pledge<String> pledge, CompletableFuture<String> basin) {
    pledge.whenSettled(settled -> {
      try {
        basin.complete(settled.get());
      } catch (Exception e) {
        basin.completeExceptionally(e);
      }
    });
  }

  void waitsOnOther(Pledge<String> pledge, Future<String> other, CompletableFuture<String> basin) {
    pledge.whenSettled(settled -> {
      try {
        basin.complete(other.get());
      } catch (Exception e) { // reported: the other future can still be running
        basin.completeExceptionally(e);
      }
    });
  }

  void waitsOnNested(CompletableFuture<Future<String>> wrapper, CompletableFuture<String> basin) {
    wrapper.thenAccept(nested -> {
      try {
        basin.complete(nested.get());
      } catch (Exception e) { // reported: the nested future can still be running
        basin.completeExceptionally(e);
      }
    });
  }

  void leasesFirst(Pledge<String> pledge, Chits chits, CompletableFuture<String> basin) {
    pledge.whenSettled(settled -> {
      try (Chit chit = chits.acquire()) {
        basin.complete(settled.get());
      } catch (Exception e) { // reported: acquire() blocks
        basin.completeExceptionally(e);
      }
    });
  }

  void flagLoop() {
    while (alive) {
      try {
        Thread.sleep(10);
      } catch (Exception e) { // reported: own flag
      }
    }
  }

  void atomicLoop() {
    while (!halting.get()) {
      try {
        Thread.sleep(10);
      } catch (Exception e) { // reported: own flag
      }
    }
  }

  void forFlagLoop() {
    for (; alive; ) {
      try {
        Thread.sleep(10);
      } catch (Exception e) { // reported: own flag
      }
    }
  }

  void interruptLoop() {
    while (!Thread.currentThread().isInterrupted()) {
      try {
        Thread.sleep(10);
      } catch (Exception e) { // reported: stops on the interrupt flag
      }
    }
  }

  void endless() {
    while (true) {
      try {
        Thread.sleep(10);
      } catch (Exception e) { // reported: no other way to stop
      }
    }
  }

  void endlessButLeaves() {
    while (true) {
      try {
        Thread.sleep(10);
      } catch (Exception e) { // reported: plain, the catch leaves the loop
        return;
      }
    }
  }

  void batch(List<Future<Object>> every) {
    for (Future<Object> f : every) {
      try {
        f.get();
      } catch (Exception e) { // reported: loop over items
      }
    }
  }

  void localFlag() {
    boolean alive = true;
    while (alive) {
      try {
        Thread.sleep(10);
      } catch (Exception e) { // reported
      }
    }
  }

  interface Trapdoor {
    void cancel(boolean refund);
  }

  void cancelsOrder(Trapdoor trapdoor) {
    try {
      Thread.sleep(10);
    } catch (Exception e) { // reported
      trapdoor.cancel(true);
    }
  }

  static class Drainer extends Thread {
    public void run() {
      try {
        while (true) {
          Thread.sleep(10);
        }
      } catch (Exception e) {
      }
    }
  }

  static class Taker extends Thread {
    private BlockingQueue<Runnable> inbox;

    public void run() {
      while (true) {
        try {
          inbox.take().run();
        } catch (Exception e) {
          return;
        }
      }
    }
  }

  static class Breaker extends Thread {
    private BlockingQueue<Runnable> inbox;

    public void run() {
      while (true) {
        try {
          inbox.take().run();
        } catch (Exception e) {
          break;
        }
      }
    }
  }

  static class Looper implements Runnable {
    public void run() {
      try {
        while (true) {
          Thread.sleep(10);
        }
      } catch (Exception e) { // reported
      }
    }
  }

  static class Napper extends Thread {
    public void run() {
      try {
        Thread.sleep(10);
      } catch (Exception e) { // reported
      }
    }
  }
}
