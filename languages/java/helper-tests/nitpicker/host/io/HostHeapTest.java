package nitpicker.host.io;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicLong;
import org.junit.jupiter.api.Test;

class HostHeapTest {
  private static final long LIMIT = 512L << 20;

  private final AtomicLong clock = new AtomicLong();
  private final AtomicLong size = new AtomicLong();
  private final AtomicInteger collections = new AtomicInteger();
  private final HostHeap heap = new HostHeap(clock::get, size::get, collections::incrementAndGet);

  @Test
  void collectsOnceAfterFiveIdleSeconds() {
    runJob();
    clock.set(TimeUnit.SECONDS.toNanos(5) - 1);
    heap.collectWhenIdle();
    assertEquals(0, collections.get());

    clock.incrementAndGet();
    heap.collectWhenIdle();
    heap.collectWhenIdle();

    assertEquals(1, collections.get());
  }

  @Test
  void collectsAHeapAboveTheLimitRightAfterAJob() {
    runJob();
    size.set(LIMIT);
    heap.collectWhenLarge();
    assertEquals(0, collections.get());

    size.incrementAndGet();
    heap.collectWhenLarge();

    assertEquals(1, collections.get());
  }

  @Test
  void leavesTheHeapAloneWhileAJobRuns() {
    runJob();
    heap.jobStarted();
    clock.set(TimeUnit.MINUTES.toNanos(1));
    size.set(LIMIT + 1);

    heap.collectWhenIdle();
    heap.collectWhenLarge();

    assertEquals(0, collections.get());
  }

  private void runJob() {
    heap.jobStarted();
    heap.jobEnded();
  }
}
