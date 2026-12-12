package e;

import static com.google.common.truth.Truth.assertThat;

import java.util.Iterator;
import java.util.List;
import java.util.Map;

class F46Ta1 {
  abstract static class Both implements Map<String, String>, Iterable<String> {}

  abstract static class Listed implements Iterable<String>, Comparable<Listed> {}

  void f(Object expected, int actualInt, char actualChar, Both actualBoth, Listed actualListed, List<String> expectedList,
      Map<String, Integer> expectedMap, Iterator<String> actualIterator, Float expectedFloat, double actualDouble,
      long actualLong, Object[] actualObjects) {
    assertThat(expected).isEqualTo(actualInt);
    assertThat(expected).isEqualTo(actualChar);
    assertThat(expected).isEqualTo(actualBoth);
    assertThat(expected).isEqualTo(actualListed);
    assertThat(expectedList).containsExactlyElementsIn(actualBoth);
    assertThat(expectedMap).isEqualTo(actualIterator);
    assertThat(expectedFloat).isWithin(0.5f).of(actualLong);
    assertThat(expected).isEqualTo(actualObjects);
    assertThat(expected).isNotEqualTo((String) null);
  }
}
