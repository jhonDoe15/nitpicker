import java.util.HashMap;
import java.util.HashSet;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;

public class Caches {
    private static Map<String, Integer> states = new ConcurrentHashMap<>();
    private final Map<Long, Runnable> timers = new HashMap<>();
    private final Set<String> pending = new HashSet<>();
    private final Object lock = new Object();
    private final Repository repository;
    private volatile Config config;
    private Config plain;
    private int hits;

    Caches(Repository repository) {
        this.repository = repository;
    }

    Config config() {
        if (config == null) {
            synchronized (this) {
                if (config == null) {
                    config = repository.load();
                }
            }
        }
        return config;
    }

    Config plainConfig() {
        if (plain == null) {
            synchronized (this) {
                if (plain == null) {
                    plain = repository.load();
                }
            }
        }
        return plain;
    }

    boolean claim(String name) {
        synchronized (pending) {
            if (pending.contains(name)) {
                return false;
            }
            pending.add(name);
            return true;
        }
    }

    void release(String name) {
        synchronized (pending) {
            pending.remove(name);
        }
    }

    void hit() {
        synchronized (lock) {
            hits++;
        }
    }

    void onOwnClass() {
        synchronized (Caches.class) {
            hits++;
        }
    }

    static void refresh(Map<String, Integer> fresh) {
        synchronized (states) {
            states = new ConcurrentHashMap<>(fresh);
        }
    }

    void cancel(long id) {
        synchronized (timers) {
            timers.remove(id);
        }
    }

    void schedule(long id, Runnable task) {
        timers.put(id, task);
    }

    void onKind(Kind kind) {
        synchronized (kind) {
            hits++;
        }
    }

    void onAnotherClass() {
        synchronized (String.class) {
            hits++;
        }
    }

    void reload() {
        synchronized (lock) {
            plain = repository.load();
        }
    }
}
