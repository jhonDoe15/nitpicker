package p;

import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;
import org.springframework.stereotype.Service;

@Service
class Helpers {
    private final Map<String, String> refreshed = new HashMap<>();
    private final Map<String, String> reloaded = new HashMap<>();
    private final Map<String, String> filled = new HashMap<>();
    private final Map<String, String> pulled = new HashMap<>();

    Helpers(ScheduledExecutorService ses, List<String> keys) {
        ses.scheduleAtFixedRate(this::refresh, 0, 1, TimeUnit.SECONDS);
        reload();
        fill();
        keys.stream().map(key -> pulled.put(key, key)).toList();
    }

    private void refresh() {
        refreshed.put("a", "b");
    }

    private void reload() {
        reloaded.put("a", "b");
    }

    private void fill() {
        filled.put("a", "b");
    }

    public void touch(Helpers other) {
        other.reload();
    }

    public String get(String key) {
        return refreshed.get(key) + reloaded.get(key) + filled.get(key) + pulled.get(key);
    }
}
