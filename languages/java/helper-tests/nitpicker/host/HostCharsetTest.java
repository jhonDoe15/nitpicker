package nitpicker.host;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.util.Properties;
import org.junit.jupiter.api.Test;

class HostCharsetTest {
  private final Properties properties = new Properties();

  @Test
  void prefersTheEncodingOfStandardOutput() {
    properties.setProperty("stdout.encoding", "UTF-16");
    properties.setProperty("native.encoding", "US-ASCII");

    assertEquals(StandardCharsets.UTF_16, HostCharset.of(properties));
  }

  @Test
  void passesOverNamesTheJvmDoesNotKnow() {
    properties.setProperty("stdout.encoding", "not a name");
    properties.setProperty("native.encoding", "US-ASCII");
    assertEquals(StandardCharsets.US_ASCII, HostCharset.of(properties));

    properties.setProperty("native.encoding", "unknown-9");
    assertEquals(Charset.defaultCharset(), HostCharset.of(properties));
  }
}
