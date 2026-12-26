package nitpicker.host.load;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;

class ExitTest {
  private static final int RETURNED = 1;
  private static final Runtime RUNTIME = Runtime.getRuntime();

  private final List<String> events = new CopyOnWriteArrayList<>();
  private final Thread hook = new Thread(() -> events.add("hook"));

  @AfterEach
  void endTheJob() {
    Exit.finish();
  }

  @Test
  void keepsTheFirstCodeWhenAToolExitsTwice() {
    JobExit job = jobOf(Thread.currentThread());
    Exit.begin(job);

    assertEquals(3, assertThrows(JobExit.ToolExit.class, () -> Exit.exit(3)).code());
    assertThrows(JobExit.ToolExit.class, () -> Exit.halt(RUNTIME, 4));

    assertEquals(3, job.finish(RETURNED));
  }

  @Test
  void leavesALaterExitFromAnotherThreadWithoutEffect() throws InterruptedException {
    JobExit job = jobOf(Thread.currentThread());
    Exit.begin(job);
    Exit.addShutdownHook(RUNTIME, hook);
    assertThrows(JobExit.ToolExit.class, () -> Exit.exit(3));

    Thread later = new Thread(() -> assertThrows(JobExit.ToolExit.class, () -> Exit.exit(4)));
    later.start();
    later.join();

    assertEquals(3, job.finish(RETURNED));
    assertEquals(List.of("hook"), events);
  }

  @Test
  void ignoresAHaltFromAnotherThreadOnceTheJobHasItsCode() throws InterruptedException {
    JobExit job = jobOf(Thread.currentThread());
    Exit.begin(job);
    assertEquals(RETURNED, job.finish(RETURNED));

    Thread later =
        new Thread(() -> assertThrows(JobExit.ToolExit.class, () -> Exit.halt(RUNTIME, 4)));
    later.start();
    later.join();

    assertEquals(List.of(), events);
  }

  @Test
  void runsTheHooksOnceWhenMainReturnsAfterAnExitFromAnotherThread() {
    JobExit job = jobOf(new Thread(() -> {}));
    Exit.begin(job);
    Exit.addShutdownHook(RUNTIME, hook);
    assertThrows(JobExit.ToolExit.class, () -> Exit.exit(6));

    assertEquals(6, job.finish(RETURNED));

    assertEquals(List.of("hook", "left with 6"), events);
  }

  @Test
  void runsTheHooksWhenTheJobReturns() {
    JobExit job = jobOf(Thread.currentThread());
    Exit.begin(job);
    Exit.addShutdownHook(RUNTIME, hook);

    assertEquals(RETURNED, job.finish(RETURNED));

    assertEquals(List.of("hook"), events);
  }

  @Test
  void leavesTheHooksOutAfterAHalt() {
    JobExit job = jobOf(Thread.currentThread());
    Exit.begin(job);
    Exit.addShutdownHook(RUNTIME, hook);
    assertThrows(JobExit.ToolExit.class, () -> Exit.halt(RUNTIME, 5));

    assertEquals(5, job.finish(RETURNED));

    assertEquals(List.of(), events);
  }

  @Test
  void reportsAnExitFromAnotherThreadAfterItsHooks() {
    Exit.begin(jobOf(new Thread(() -> {})));
    Exit.addShutdownHook(RUNTIME, hook);

    assertThrows(JobExit.ToolExit.class, () -> Exit.exit(6));

    assertEquals(List.of("hook", "left with 6"), events);
  }

  @Test
  void reportsAHaltFromAnotherThreadWithoutHooks() {
    Exit.begin(jobOf(new Thread(() -> {})));
    Exit.addShutdownHook(RUNTIME, hook);

    assertThrows(JobExit.ToolExit.class, () -> Exit.halt(RUNTIME, 7));

    assertEquals(List.of("left with 7"), events);
  }

  @Test
  void holdsEachHookOnceUntilItIsRemoved() {
    JobExit job = jobOf(Thread.currentThread());
    Exit.begin(job);
    Exit.addShutdownHook(RUNTIME, hook);

    assertThrows(IllegalArgumentException.class, () -> Exit.addShutdownHook(RUNTIME, hook));
    assertTrue(Exit.removeShutdownHook(RUNTIME, hook));
    assertEquals(RETURNED, job.finish(RETURNED));

    assertFalse(Exit.removeShutdownHook(RUNTIME, hook));
    assertEquals(List.of(), events);
  }

  @Test
  void reportsNothingOnceTheJobIsOver() {
    Exit.begin(jobOf(new Thread(() -> {})));
    Exit.finish();

    assertThrows(JobExit.ToolExit.class, () -> Exit.exit(8));

    assertEquals(List.of(), events);
  }

  private JobExit jobOf(Thread thread) {
    return new JobExit(thread, code -> events.add("left with " + code));
  }
}
