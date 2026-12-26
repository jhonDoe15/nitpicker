package nitpicker.kotlinpsi;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.concurrent.Callable;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.FutureTask;
import nitpicker.kotlinpsi.design.DesignFacts;
import nitpicker.kotlinpsi.design.model.Source;
import nitpicker.kotlinpsi.input.Options;
import nitpicker.kotlinpsi.input.SourceReader;
import org.jetbrains.kotlin.com.intellij.openapi.Disposable;
import org.jetbrains.kotlin.com.intellij.openapi.util.Disposer;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class ReportsTest {
  private static final long LARGE_STACK = 1L << 28;
  private static final long SMALL_STACK = 1L << 18;
  private static final int DEPTH = 3000;
  private static final Path EXPECTED =
      Path.of("helper-tests", "nitpicker", "kotlinpsi", "expected", "too-deep.txt");

  private final ByteArrayOutputStream printed = new ByteArrayOutputStream();
  private final PrintStream problems = new PrintStream(printed, true, StandardCharsets.UTF_8);
  private final Disposable disposable = Disposer.newDisposable();

  @TempDir private Path root;

  @AfterEach
  void endTheParser() {
    Disposer.dispose(disposable);
  }

  @Test
  void skipsASourceThatIsTooDeeplyNested()
      throws ExecutionException, InterruptedException, IOException {
    writeDeep();
    Options options = options();
    Reports reports = onStack(LARGE_STACK, () -> reports(options, this::design));
    Path written =
        onStack(
            SMALL_STACK,
            () -> {
              reports.write(options);
              return options.factsOutput();
            });
    assertEquals(
        List.of(
            "Deep.kt: too deeply nested to measure the functions; the file is skipped",
            "Deep.kt: too deeply nested to count the detekt rules; the file is skipped",
            "Deep.kt: too deeply nested to collect review facts; the file is skipped",
            "Deep.kt: deep is too deeply nested for design facts",
            "Deep.kt: mutation facts could not be collected (java.lang.StackOverflowError); the"
                + " file is skipped"),
        problems());
    String facts = Files.readString(written);
    String skipped = "{\"files\":[{\"file\":\"Deep.kt\",\"test\":false,\"skipped\":true}]";
    assertTrue(facts.startsWith(skipped), facts);
  }

  @Test
  void writesTheOtherReportsWhenTheDesignFactsFail() throws IOException {
    Files.writeString(root.resolve("Kept.kt"), "fun kept() = 1");
    Options options = options();
    Reports.Design failing =
        sources -> {
          throw new IllegalStateException("no design");
        };
    reports(options, failing).write(options);
    assertEquals(
        List.of("design facts failed: java.lang.IllegalStateException: no design"), problems());
    String facts = Files.readString(options.factsOutput());
    String error = "\"design\":{\"error\":\"java.lang.IllegalStateException: no design\"}}\n";
    assertTrue(facts.endsWith(error), facts);
    assertTrue(Files.readString(options.metricsOutput()).contains("\"name\":\"kept\""));
  }

  @Test
  void leavesOutTheTargetsThatAreTooDeeplyNested()
      throws ExecutionException, InterruptedException, IOException {
    writeDeep();
    Files.writeString(
        root.resolve("Users.kt"),
        """
        interface Box { val open: Int }
        val users = listOf(::deep)
        val others = listOf(::deep, ::kept)
        fun kept(box: Box) = 1
        fun passes(box: Box) = deep(1, box)
        fun gives(box: Box) = kept(box)
        fun both(box: Box) { deep(1, box); kept(box) }
        fun refers() = ::deep
        """);
    Options options = options();
    Reports reports = onStack(LARGE_STACK, () -> reports(options, this::design));
    String facts =
        onStack(
            SMALL_STACK,
            () -> {
              reports.write(options);
              return Files.readString(options.factsOutput());
            });
    String design = facts.substring(facts.indexOf("\"design\""));
    assertEquals(Files.readString(EXPECTED), design.replace("},{", "},\n{"));
  }

  private void writeDeep() throws IOException {
    String deep = "(".repeat(DEPTH) + "size" + " + 1)".repeat(DEPTH);
    Files.writeString(root.resolve("Deep.kt"), "fun deep(size: Int, box: Box? = null) = " + deep);
  }

  private Options options() {
    String metrics = root.resolve("metrics.json").toString();
    String facts = root.resolve("facts.json").toString();
    return Options.of(null, false, metrics, facts, root.toString(), "");
  }

  private Object design(List<Source> sources) {
    return DesignFacts.build(problems, sources, false);
  }

  private Reports reports(Options options, Reports.Design design) throws IOException {
    return new Reports(problems, new SourceReader(disposable, "").read(options), design);
  }

  private List<String> problems() {
    return printed.toString(StandardCharsets.UTF_8).lines().toList();
  }

  private static <T> T onStack(long bytes, Callable<T> work)
      throws ExecutionException, InterruptedException {
    FutureTask<T> task = new FutureTask<>(work);
    new Thread(null, task, "small-or-large-stack", bytes).start();
    return task.get();
  }
}
