package nitpicker.kotlinpsi.json;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.Arrays;
import java.util.List;
import java.util.Map;
import nitpicker.kotlinpsi.syntax.Psi;
import org.junit.jupiter.api.Test;

class JsonTest {
  @Test
  void writesNestedValuesAndLeavesOutAbsentMapEntries() {
    Map<String, Object> value =
        Psi.m("count", 2, "open", false, "absent", null, "names", Arrays.asList("a", null));
    assertEquals("{\"count\":2,\"open\":false,\"names\":[\"a\",null]}", Json.of(value));
  }

  @Test
  void writesRawTextAsItIs() {
    assertEquals("[{\"a\":1},2]", Json.of(List.of(new Json.Raw("{\"a\":1}"), 2)));
  }

  @Test
  void escapesQuotesBackslashesAndControlCharacters() {
    assertEquals("\"\\\"\\\\\\n\\r\\t\\u0001é\"", Json.quote("\"\\\n\r\t\u0001é"));
  }
}
