package nitpicker.host.io;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertSame;

import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

class JobStreamsTest {
  private final ByteArrayOutputStream out = new ByteArrayOutputStream();
  private final ByteArrayOutputStream err = new ByteArrayOutputStream();

  @BeforeEach
  void installTheStreams() {
    JobStreams.install(StandardCharsets.UTF_8);
  }

  @Test
  void installsTheStreamsOnce() {
    PrintStream installed = System.out;

    JobStreams.install(StandardCharsets.UTF_8);

    assertSame(installed, System.out);
  }

  @Test
  void sendsTheOutputOfAJobToItsOwnBuffers() {
    JobStreams.begin(out, err);
    System.out.print("output");
    System.out.write('!');
    System.err.print("problem");
    JobStreams.end();
    System.out.print("");
    System.err.print("");

    assertEquals("output!", out.toString(StandardCharsets.UTF_8));
    assertEquals("problem", err.toString(StandardCharsets.UTF_8));
  }

  @Test
  void keepsWhatFollowsAJobOutOfItsBuffers() {
    JobStreams.begin(out, err);
    JobStreams.end();

    System.out.println();
    System.err.println();

    assertEquals(0, out.size() + err.size());
  }
}
