package shop.state.meters;

import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import org.springframework.stereotype.Component;

@Component
public class SettingsStore {
  private final Map<String, String> settings = new ConcurrentHashMap<>();
  private final Map<String, String> shared = new ConcurrentHashMap<>();
  private final Map<String, String> overrides = new ConcurrentHashMap<>();
  private final Map<String, String> fallbacks = new ConcurrentHashMap<>();

  public void reload(String kind) {
    settings.put(kind, kind.trim());
  }

  public void reloadShared(String kind) {
    shared.put(kind, kind.trim());
  }

  public void fallback(String kind, String value) {
    fallbacks.put(kind, value);
  }

  public void override(String kind, String value) {
    overrides.put(kind, value);
  }
}
