import java.util.HashMap;
import java.util.Map;
import java.util.Properties;

public class Settings {
  private static final Properties CONFIG = new Properties();
  private static final Map<String, String> TABLE = new HashMap<>();

  private static String systemRule;
  private static Integer poolSize;
  private static String keyed;
  private static String fresh;
  private static String mapped;

  static String systemRule() {
    if (systemRule == null) {
      systemRule = CONFIG.getProperty("system.rule");
    }
    return systemRule;
  }

  static Integer poolSize() {
    if (poolSize == null) {
      poolSize = Integer.valueOf(CONFIG.getProperty("pool.size", "4"));
    }
    return poolSize;
  }

  static String keyed() {
    if (keyed == null) {
      keyed = CONFIG.getProperty(key());
    }
    return keyed;
  }

  static String fresh() {
    if (fresh == null) {
      fresh = load().getProperty("fresh");
    }
    return fresh;
  }

  static String mapped() {
    if (mapped == null) {
      mapped = TABLE.get("mapped");
    }
    return mapped;
  }

  private static String key() {
    return "k" + System.nanoTime();
  }

  private static Properties load() {
    return new Properties();
  }
}
