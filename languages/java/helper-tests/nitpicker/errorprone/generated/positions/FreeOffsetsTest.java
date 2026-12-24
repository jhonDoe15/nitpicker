package nitpicker.errorprone.generated.positions;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.ArrayList;
import java.util.List;
import java.util.stream.Stream;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.Arguments;
import org.junit.jupiter.params.provider.MethodSource;

class FreeOffsetsTest {
  static Stream<Arguments> texts() {
    return Stream.of(
        Arguments.of("a  b   c", List.of(6, 5, 2)),
        Arguments.of("  a", List.of(1)),
        Arguments.of("//  x\n\n//  y\r\r//  z", List.of(13, 6)),
        Arguments.of("/*  */  /*  ", List.of(7)),
        Arguments.of("\"  \\\"  \"  '  '  a / b", List.of(15, 9)),
        Arguments.of("\"  \n  \"  \r  '  ", List.of(11, 10, 5, 4)),
        Arguments.of("\"\"\"\n  \"  \\\"\"\"  \"\"\"  a", List.of(19)));
  }

  @ParameterizedTest
  @MethodSource("texts")
  void findsTheWhitespaceOutsideCommentsAndLiterals(String text, List<Integer> expected) {
    List<Integer> found = new ArrayList<>();
    FreeOffsets.of(text).forEachRemaining((Integer offset) -> found.add(offset));

    assertEquals(expected, found);
  }
}
