package nitpicker.host.io;

import java.io.IOException;
import java.io.OutputStream;
import java.io.PrintStream;
import java.nio.charset.Charset;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicReference;
import java.util.function.Function;

public final class JobStreams {
  private static final Targets JVM = new Targets(System.out, System.err);
  private static final AtomicReference<Targets> CURRENT = new AtomicReference<>(JVM);
  private static final AtomicBoolean INSTALLED = new AtomicBoolean();

  private JobStreams() {}

  public static void install(Charset charset) {
    if (INSTALLED.compareAndSet(false, true)) {
      System.setOut(new PrintStream(new Switch(Targets::out), true, charset));
      System.setErr(new PrintStream(new Switch(Targets::err), true, charset));
    }
  }

  public static void begin(OutputStream jobOut, OutputStream jobErr) {
    CURRENT.set(new Targets(jobOut, jobErr));
  }

  public static void end() {
    System.out.flush();
    System.err.flush();
    CURRENT.set(JVM);
  }

  private record Targets(OutputStream out, OutputStream err) {}

  private static final class Switch extends OutputStream {
    private final Function<Targets, OutputStream> choice;

    Switch(Function<Targets, OutputStream> choice) {
      this.choice = choice;
    }

    private OutputStream target() {
      return choice.apply(CURRENT.get());
    }

    @Override
    public void write(int value) throws IOException {
      target().write(value);
    }

    @Override
    public void write(byte[] bytes, int offset, int length) throws IOException {
      target().write(bytes, offset, length);
    }

    @Override
    public void flush() throws IOException {
      target().flush();
    }
  }
}
