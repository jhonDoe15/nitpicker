package nitpicker.host;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.CsvSource;

class WireTest {
  @Test
  void readsBackTheTextsThatWereWritten() throws IOException {
    ByteArrayOutputStream sent = new ByteArrayOutputStream();

    Wire.writeStrings(sent, "run", "", "é\n");

    assertEquals(
        List.of("run", "", "é\n"), Wire.readStrings(new ByteArrayInputStream(sent.toByteArray())));
  }

  @ParameterizedTest
  @CsvSource({"-1", "1000001"})
  void refusesACountOfFramesOutsideTheLimits(int count) {
    IOException refused = assertThrows(IOException.class, () -> Wire.readStrings(numbers(count)));

    assertEquals("bad frame count " + count, refused.getMessage());
  }

  @ParameterizedTest
  @CsvSource({"-1", "536870913"})
  void refusesALengthOfAFrameOutsideTheLimits(int length) {
    IOException refused =
        assertThrows(IOException.class, () -> Wire.readStrings(numbers(1, length)));

    assertEquals("bad frame length " + length, refused.getMessage());
  }

  private static ByteArrayInputStream numbers(int... values) {
    ByteBuffer bytes = ByteBuffer.allocate(values.length * Integer.BYTES);
    for (int value : values) {
      bytes.putInt(value);
    }
    return new ByteArrayInputStream(bytes.array());
  }
}
