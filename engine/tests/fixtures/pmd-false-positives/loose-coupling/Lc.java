import java.awt.RenderingHints;
import java.util.ArrayList;
import java.util.EnumSet;
import java.util.HashMap;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.concurrent.ConcurrentHashMap;
class Lc {
  enum Day { MON }
  static class Ordered extends HashMap<String, String> {
    String firstKey() { return keySet().iterator().next(); }
  }
  private final RenderingHints hints = null;
  private final Ordered ordered = new Ordered();
  private HashMap<String, String> m = new HashMap<>();
  private ConcurrentHashMap<String, String> c = new ConcurrentHashMap<>();
  ArrayList<String> names() { return new ArrayList<>(); }
  void days(EnumSet<Day> days) {}
  private final IdentityHashMap<Object, String> byIdentity = new IdentityHashMap<>();
  List<String> fine() { return List.of(); }
}
