import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.atomic.AtomicLong;

public class Lazy {
  enum Mode { ON, OFF }

  private static final String FALLBACK = "none";
  private static final AtomicLong COUNTER = new AtomicLong();
  private static final List<String> LISTENERS = new ArrayList<>();

  private static String rule;
  private static Long limit;
  private static Mode mode;
  private static Map<String, String> cache;
  private static Lazy instance;
  private static Object handle;
  private static String token;
  private static Long sequence;
  private static String header;
  private static String fallback;
  private static Mode start;
  private static String session;
  private static String stamp;
  private static Boolean started;
  private static String label;
  private static String name;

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

  static String token() {
    if (token == null) {
      token = UUID.randomUUID().toString();
    }
    return token;
  }

  static Long sequence() {
    if (sequence == null) {
      sequence = COUNTER.incrementAndGet();
    }
    return sequence;
  }

  static String header() {
    if (header == null) {
      header = "Bearer ";
      header += System.getenv("APP_TOKEN");
    }
    return header;
  }

  static String fallback() {
    if (fallback == null) {
      fallback = FALLBACK;
    }
    return fallback;
  }

  static Mode start() {
    if (start == null) {
      start = Mode.ON;
    }
    return start;
  }

  static String session() {
    if (session == null) {
      session = open();
    }
    return session;
  }

  private static String open() {
    return "s";
  }

  static String stamp() {
    if (stamp == null) {
      stamp = String.valueOf(COUNTER);
    }
    return stamp;
  }

  static Boolean started() {
    if (started == null) {
      startDaemon();
      started = true;
    }
    return started;
  }

  static String label() {
    if (label == null) {
      label = System.getProperty("app.label");
      LISTENERS.add("registered");
    }
    return label;
  }

  static String name(String FALLBACK) {
    if (name == null) {
      name = FALLBACK;
    }
    return name;
  }

  private static void startDaemon() {}
}
