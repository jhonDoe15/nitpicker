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

  public static void halt(int code) {
    current().leave(code, true);
  }

  public static void addHook(Thread hook) {
    current().addHook(hook);
  }

  public static boolean removeHook(Thread hook) {
    return current().removeHook(hook);
  }
}
