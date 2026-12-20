package p;

import java.util.EnumMap;
import java.util.Map;

class Counters {
  enum Stat { X, Y }

  private final Map<Stat, long[]> values = new EnumMap<>(Stat.class);
  private final Map<Stat, long[]> other = new EnumMap<>(Stat.class);

  private void addIfMissing(Stat s) {
    values.computeIfAbsent(s, key -> new long[1]);
  }

  private void guarded(Stat s) {
    if (!other.containsKey(s)) {
      other.put(s, new long[1]);
    }
  }

  void viaComputeIfAbsent(Stat s, long v) {
    addIfMissing(s);
    values.get(s)[0] = v;
  }

  void viaGuard(Stat s, long v) {
    guarded(s);
    other.get(s)[0] = v;
  }

  void noHelper(Stat s, long v) {
    values.get(s)[0] = v;
  }

  void otherMap(Stat s, long v) {
    addIfMissing(s);
    other.get(s)[0] = v;
  }

  private void settle(String name) {
    other.computeIfAbsent(Stat.X, key -> new long[1]);
  }

  private void settle(Stat s) {
    values.computeIfAbsent(s, key -> new long[1]);
  }

  void overloaded(Stat s, long v) {
    settle(s);
    values.get(s)[0] = v;
    settle("x");
    other.get(s)[0] = v;
  }
}
