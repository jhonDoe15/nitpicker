package nitpicker.errorprone.generated;

import java.util.*;

public record Added(Map<Long, Boolean> places, Map<Long, Long> moved) {
  static final Added NOTHING = new Added(Map.of(), Map.of());

  boolean holdsOnlyAdded(long position) {
    return Boolean.FALSE.equals(places.get(position));
  }
}
