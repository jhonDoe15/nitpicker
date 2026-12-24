package nitpicker.host.load;

import java.util.Objects;
import java.util.concurrent.atomic.AtomicReference;

public final class Exit {
  private static final AtomicReference<JobExit> CURRENT = new AtomicReference<>(JobExit.ofNoJob());

  private Exit() {}

  private static JobExit current() {
    return Objects.requireNonNull(CURRENT.get());
  }

  public static void begin(JobExit job) {
    CURRENT.set(job);
  }

  public static void finish() {
    CURRENT.set(JobExit.ofNoJob());
  }

  public static void exit(int code) {
    current().leave(code, false);
  }

  public static void exit(Runtime runtime, int code) {
    Objects.requireNonNull(runtime);
    exit(code);
  }

  public static void halt(Runtime runtime, int code) {
    Objects.requireNonNull(runtime);
    current().leave(code, true);
  }

  public static void addShutdownHook(Runtime runtime, Thread hook) {
    Objects.requireNonNull(runtime);
    current().addHook(hook);
  }

  public static boolean removeShutdownHook(Runtime runtime, Thread hook) {
    Objects.requireNonNull(runtime);
    return current().removeHook(hook);
  }
}
