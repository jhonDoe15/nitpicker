package nitpicker.kotlinpsi;

import java.io.IOException;
import java.io.PrintStream;
import java.util.List;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.FutureTask;
import nitpicker.kotlinpsi.design.DesignFacts;
import nitpicker.kotlinpsi.input.Options;
import nitpicker.kotlinpsi.input.ParsedSource;
import nitpicker.kotlinpsi.input.SourceReader;
import nitpicker.kotlinpsi.input.UnreadableSourceException;
import org.jetbrains.kotlin.com.intellij.openapi.Disposable;
import org.jetbrains.kotlin.com.intellij.openapi.util.Disposer;

/**
 * Writes the reports of the Kotlin preset.
 *
 * <p>It parses the Kotlin sources of a module once with the PSI parser of the pinned Kotlin
 * compiler (it never compiles them):
 *
 * <pre>
 * java -Dnitpicker.kotlinCompiler=VERSION -cp COMPILER_JARS:CLASSES nitpicker.kotlinpsi.KotlinPsi
 *     METRICS.json FACTS.json PROJECT_DIR ROOT...</pre>
 *
 * <p>A root prefixed {@code test:} holds test sources. The system property {@code
 * nitpicker.kotlinPsi.excluded}, or an argument {@code --excluded=FILE}, names a file of paths
 * relative to PROJECT_DIR, one per line, that the build excludes from its source sets: they are not
 * read. The argument {@code --published} stands for the system property {@code
 * nitpicker.published}; arguments reach a run in a shared JVM, where properties do not. {@link
 * Reports} says what each report covers. A syntax error ends the run: the sources compiled, so the
 * pinned compiler does not read them.
 */
public final class KotlinPsi {
  private static final long STACK_BYTES = Long.getLong("nitpicker.stackBytes", 1L << 29);

  private KotlinPsi() {}

  public static void main(String[] args) throws InterruptedException {
    System.exit(run(System.err, args));
  }

  public static int run(PrintStream problems, String... args) throws InterruptedException {
    FutureTask<Integer> task = new FutureTask<>(() -> report(problems, args));
    new Thread(null, task, "kotlin-psi", STACK_BYTES).start();
    try {
      return task.get();
    } catch (ExecutionException failed) {
      problems.println("KotlinPsi failed: " + failed.getCause());
      return 1;
    }
  }

  private static int report(PrintStream problems, String... args) throws IOException {
    Options options =
        Options.of(
            System.getProperty("nitpicker.kotlinPsi.excluded"),
            Boolean.getBoolean("nitpicker.published"),
            args);
    String compiler = System.getProperty("nitpicker.kotlinCompiler", "(unknown)");
    Disposable disposable = Disposer.newDisposable();
    try {
      Reports.Design design =
          production -> DesignFacts.build(problems, production, options.published());
      List<ParsedSource> sources = new SourceReader(disposable, compiler).read(options);
      new Reports(problems, sources, design).write(options);
      return 0;
    } catch (UnreadableSourceException unreadable) {
      problems.println(unreadable.getMessage());
      return 1;
    } finally {
      Disposer.dispose(disposable);
    }
  }
}
