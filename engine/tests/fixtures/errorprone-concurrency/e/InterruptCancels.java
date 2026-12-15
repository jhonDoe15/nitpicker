package e;

import java.util.concurrent.BlockingQueue;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Future;

/** A cancel is handling only as the catch's first act, on the awaited work, with no loop left running. */
class InterruptCancels {
  private int nicks;

  void notesThenCancels(Future<?> parcel) {
    try {
      parcel.get();
    } catch (Exception e) {
      System.err.println("parcel abandoned");
      parcel.cancel(true);
    }
  }

  void cancelsAndBreaksOut(ExecutorService pool) {
    while (!Thread.currentThread().isInterrupted()) {
      Future<?> parcel = pool.submit(() -> {});
      try {
        parcel.get();
      } catch (Exception e) {
        parcel.cancel(true);
        break;
      }
    }
  }

  void cancelsAndReturnsFromNest(ExecutorService pool, int laps) {
    for (int round = 0; round < laps; round++) {
      while (true) {
        Future<?> parcel = pool.submit(() -> {});
        try {
          parcel.get();
        } catch (Exception e) {
          parcel.cancel(true);
          return;
        }
      }
    }
  }

  void cancelsButSpins(ExecutorService pool) {
    while (true) {
      Future<?> parcel = pool.submit(() -> {});
      try {
        parcel.get();
      } catch (Exception e) { // reported: the loop runs on
        parcel.cancel(true);
      }
    }
  }

  void breaksOnlyTheInnerLoop(ExecutorService pool, int laps) {
    for (int round = 0; round < laps; round++) {
      while (true) {
        Future<?> parcel = pool.submit(() -> {});
        try {
          parcel.get();
        } catch (Exception e) { // reported: the outer loop runs on
          parcel.cancel(true);
          break;
        }
      }
    }
  }

  void cancelsAnotherFuture(Future<?> parcel, Future<?> decoy) {
    try {
      parcel.get();
    } catch (Exception e) { // reported: the awaited work goes on
      decoy.cancel(true);
    }
  }

  void cancelsBehindAGuard(Future<?> parcel, boolean quiet) {
    try {
      parcel.get();
    } catch (Exception e) { // reported: the guard may skip the cancel
      if (quiet) {
        return;
      }
      parcel.cancel(true);
    }
  }

  void countsThenCancels(Future<?> parcel) {
    try {
      parcel.get();
    } catch (Exception e) { // reported: work comes before the cancel
      nicks++;
      parcel.cancel(true);
    }
  }

  static class Sorter extends Thread {
    private final BlockingQueue<Runnable> tray;

    Sorter(BlockingQueue<Runnable> tray) {
      this.tray = tray;
    }

    @Override
    public void run() {
      try {
        while (true) {
          tray.take().run();
        }
      } catch (Exception e) { // reported: run() goes on after the loop
        System.err.println("sorter paused");
      }
      tray.clear();
    }
  }

  static class Stacker extends Thread {
    private final BlockingQueue<Runnable> tray;

    Stacker(BlockingQueue<Runnable> tray) {
      this.tray = tray;
    }

    @Override
    public void run() {
      while (true) {
        try {
          tray.take().run();
        } catch (Exception e) { // reported: run() goes on after the loop
          break;
        }
      }
      tray.clear();
    }
  }

  static class Dozer extends Thread {
    @Override
    public void run() {
      try {
        Thread.sleep(10);
      } catch (Exception e) { // reported: no loop to end
        System.err.println("dozer woke");
      }
    }
  }
}
