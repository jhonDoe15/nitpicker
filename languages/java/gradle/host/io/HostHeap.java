package nitpicker.host.io;

import java.util.Objects;
import java.util.OptionalLong;
import java.util.concurrent.atomic.AtomicReference;
import java.util.function.LongSupplier;

public final class HostHeap {
  private static final long LARGE_BYTES = 512L * 1024 * 1024;
  private static final long IDLE_NANOS = 5_000_000_000L;

  private final LongSupplier clock;
  private final LongSupplier size;
  private final Runnable collector;
  private final AtomicReference<OptionalLong> idleSince =
      new AtomicReference<>(OptionalLong.empty());

  HostHeap(LongSupplier clock, LongSupplier size, Runnable collector) {
    this.clock = clock;
    this.size = size;
    this.collector = collector;
  }

  public static HostHeap ofJvm() {
    return new HostHeap(System::nanoTime, Runtime.getRuntime()::totalMemory, System::gc);
  }

  public void jobStarted() {
    idleSince.set(OptionalLong.empty());
  }

  public void jobEnded() {
    idleSince.set(OptionalLong.of(clock.getAsLong()));
  }

  public void collectWhenLarge() {
    if (size.getAsLong() > LARGE_BYTES) {
      collectAfter(0);
    }
  }

  public void collectWhenIdle() {
    collectAfter(IDLE_NANOS);
  }

  private void collectAfter(long idleNanos) {
    long latest = clock.getAsLong() - idleNanos;
    OptionalLong since =
        idleSince.getAndUpdate(ended -> isIdleSince(ended, latest) ? OptionalLong.empty() : ended);
    if (isIdleSince(Objects.requireNonNull(since), latest)) {
      collector.run();
    }
  }

  private static boolean isIdleSince(OptionalLong ended, long latest) {
    return ended.isPresent() && latest - ended.getAsLong() >= 0;
  }
}
