import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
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

    private final Map<String, Integer> counters = new ConcurrentHashMap<>();
    private final Map<String, Integer> totals = new ConcurrentHashMap<>();
    private final List<String> log = new ArrayList<>();
    private volatile List<String> names;
    volatile Config open;

    void onALocal() {
        Object guard = new Object();
        synchronized (guard) {
            hits++;
        }
    }

    void onAParameterNamedLikeTheLock(Object lock) {
        synchronized (lock) {
            hits++;
        }
    }

    void countOnce(String key) {
        synchronized (counters) {
            if (!counters.containsKey(key)) {
                counters.put(key, 1);
            }
        }
    }

    Integer counter(String key) {
        return counters.get(key);
    }

    void totalOnce(String key) {
        synchronized (totals) {
            if (!totals.containsKey(key)) {
                totals.put(key, 1);
            }
        }
    }

    void resetTotals() {
        totals.replaceAll((key, value) -> 0);
    }

    void append(String line) {
        synchronized (log) {
            log.add(line);
        }
    }

    List<String> lines() {
        return log;
    }

    List<String> names() {
        if (names == null) {
            synchronized (this) {
                if (names == null) {
                    names = new ArrayList<>();
                    names.add("first");
                }
            }
        }
        return names;
    }

    Config openConfig() {
        if (open == null) {
            synchronized (this) {
                if (open == null) {
                    open = repository.load();
                }
            }
        }
        return open;
    }
}
