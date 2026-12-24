package nitpicker.host.io;

public final class HostHeap {
  private static final long LARGE_BYTES = 512L * 1024 * 1024;
  private static final long IDLE_NANOS = 5_000_000_000L;

  private long idleSince;
  private boolean uncollected;

  public synchronized void jobStarted() {
    uncollected = false;
  }

  public synchronized void jobEnded() {
    idleSince = System.nanoTime();
    uncollected = true;
  }

  public void collectWhenLarge() {
    if (Runtime.getRuntime().totalMemory() > LARGE_BYTES) {
      collectAfter(0);
    }
  }

  public void collectWhenIdle() {
    collectAfter(IDLE_NANOS);
  }

  private void collectAfter(long idleNanos) {
    if (takeIdle(idleNanos)) {
      System.gc();
    }
  }

  private synchronized boolean takeIdle(long idleNanos) {
    boolean idle = uncollected && System.nanoTime() - idleSince >= idleNanos;
    if (idle) {
      uncollected = false;
    }
    return idle;
  }
}
