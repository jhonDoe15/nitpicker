package p;

import java.util.concurrent.BlockingQueue;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Future;
import java.util.concurrent.atomic.AtomicBoolean;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/** A cancel is handling only as the catch's first act, on the awaited work, with no loop left running. */
class InterruptCancels {
  private static final Logger LOG = LoggerFactory.getLogger(InterruptCancels.class);
  private int nicks;
  private volatile boolean humming = true;
  private volatile boolean docked;
  private volatile boolean drowsy = true;
  private final AtomicBoolean lull = new AtomicBoolean();

  void notesThenCancels(Future<?> parcel) throws ExecutionException {
    try {
      parcel.get();
    } catch (InterruptedException e) {
      LOG.info("parcel abandoned");
      parcel.cancel(true);
    }
  }

  void cancelsAndBreaksOut(ExecutorService pool) throws ExecutionException {
    while (!Thread.currentThread().isInterrupted()) {
      Future<?> parcel = pool.submit(() -> {});
      try {
        parcel.get();
      } catch (InterruptedException e) {
        parcel.cancel(true);
        break;
      }
    }
  }

  void cancelsAndReturnsFromNest(ExecutorService pool, int laps) throws ExecutionException {
    for (int round = 0; round < laps; round++) {
      while (true) {
        Future<?> parcel = pool.submit(() -> {});
        try {
          parcel.get();
        } catch (InterruptedException e) {
          parcel.cancel(true);
          return;
        }
      }
    }
  }

  void cancelsButSpins(ExecutorService pool) throws ExecutionException {
    while (true) {
      Future<?> parcel = pool.submit(() -> {});
      try {
        parcel.get();
      } catch (InterruptedException e) { // reported: the loop runs on
        parcel.cancel(true);
      }
    }
  }

  void breaksOnlyTheInnerLoop(ExecutorService pool, int laps) throws ExecutionException {
    for (int round = 0; round < laps; round++) {
      while (true) {
        Future<?> parcel = pool.submit(() -> {});
        try {
          parcel.get();
        } catch (InterruptedException e) { // reported: the outer loop runs on
          parcel.cancel(true);
          break;
        }
      }
    }
  }

  void cancelsAnotherFuture(Future<?> parcel, Future<?> decoy) throws ExecutionException {
    try {
      parcel.get();
    } catch (InterruptedException e) { // reported: the awaited work goes on
      decoy.cancel(true);
    }
  }

  void cancelsBehindAGuard(Future<?> parcel, boolean quiet) throws ExecutionException {
    try {
      parcel.get();
    } catch (InterruptedException e) { // reported: the guard may skip the cancel
      if (quiet) {
        return;
      }
      parcel.cancel(true);
    }
  }

  void countsThenCancels(Future<?> parcel) throws ExecutionException {
    try {
      parcel.get();
    } catch (InterruptedException e) { // reported: work comes before the cancel
      nicks++;
      parcel.cancel(true);
    }
  }

  void rouse() {
    humming = true;
    docked = false;
    drowsy = false;
    lull.set(false);
  }

  void hummingOnlySetTrue() {
    while (humming) {
      try {
        Thread.sleep(500);
      } catch (InterruptedException e) { // reported: nothing ends the loop
        LOG.debug("hum");
      }
    }
  }

  void dockedNeverRaised() {
    while (!docked) {
      try {
        Thread.sleep(500);
      } catch (InterruptedException e) { // reported: nothing ends the loop
        LOG.debug("dock");
      }
    }
  }

  void lullNeverRaised() {
    while (!lull.get()) {
      try {
        Thread.sleep(500);
      } catch (InterruptedException e) { // reported: nothing ends the loop
        LOG.debug("lull");
      }
    }
  }

  boolean drowsyCatchReturns() {
    while (drowsy) {
      try {
        Thread.sleep(500);
      } catch (InterruptedException e) { // reported: the catch leaves the flag loop
        return false;
      }
    }
    return true;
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
      } catch (InterruptedException e) { // reported: run() goes on after the loop
        LOG.info("sorter paused");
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
        } catch (InterruptedException e) { // reported: run() goes on after the loop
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
      } catch (InterruptedException e) { // reported: no loop to end
        LOG.info("dozer woke");
      }
    }
  }
}
