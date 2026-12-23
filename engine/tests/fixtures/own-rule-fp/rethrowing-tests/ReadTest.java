import java.io.IOException;
import java.io.UncheckedIOException;
import org.junit.jupiter.api.Test;

class ReadTest {
  @Test
  void wraps() {
    try {
      read();
    } catch (IOException e) {
      throw new UncheckedIOException(e);
    }
  }

  @Test
  void swallows() {
    try {
      read();
    } catch (IOException e) {
    }
  }

  @Test
  void mixed() {
    try {
      read();
    } catch (IOException e) {
      throw new UncheckedIOException(e);
    } catch (RuntimeException e) {
      read2();
    }
  }

  @Test
  void skips() {
    try {
      read();
    } catch (IOException e) {
      throw new TestAbortedException("flaky", e);
    }
  }

  void read() throws IOException {}

  void read2() {}
}
