import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import nitpicker.designfacts.JsonOut;
import org.junit.jupiter.api.Test;

class JsonOutTest {
  @Test
  void writesNestedValuesAndLeavesOutAbsentOnes() {
    Map<String, Object> value = new LinkedHashMap<>();
    value.put("count", 2);
    value.put("open", false);
    value.put("absent", null);
    value.put("names", List.of("a", "b"));
    assertEquals("{\"count\":2,\"open\":false,\"names\":[\"a\",\"b\"]}", JsonOut.of(value));
  }

  @Test
  void escapesQuotesBackslashesAndControlCharacters() {
    assertEquals("\"\\\"\\\\\\n\\r\\t\\u0001é\"", JsonOut.of("\"\\\n\r\t\u0001é"));
  }
}
