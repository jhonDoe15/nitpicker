import java.util.HashMap;
import java.util.Map;

public class Lazy {
  enum Mode { ON, OFF }

  private static String rule;
  private static Long limit;
  private static Mode mode;
  private static Map<String, String> cache;
  private static Lazy instance;
  private static Object handle;

  static String rule() {
    if (rule == null) {
      rule = System.getProperty("app.rule");
    }
    return rule;
  }

  static Long limit() {
    if (limit == null) {
      limit = Long.getLong("app.limit", 10L);
    }
    return limit;
  }

  static Mode mode() {
    if (mode == null) {
      mode = Mode.valueOf(System.getProperty("app.mode", "ON"));
    }
    return mode;
  }

  static Map<String, String> cache() {
    if (cache == null) {
      cache = new HashMap<>();
    }
    return cache;
  }

  static Lazy instance() {
    if (instance == null) {
      instance = new Lazy();
    }
    return instance;
  }

  static Object handle() {
    if (handle == null) {
      handle = System.getProperty("app.handle");
    }
    return handle;
  }

  static String both() {
    if (rule == null) {
      rule = "fixed";
      cache = new HashMap<>();
    }
    return rule;
  }
}
