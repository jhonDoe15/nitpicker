import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.Function;

public class Caches {
    private static Map<String, Integer> states = new ConcurrentHashMap<>();
    private static int classHits;
    private static int staticCount;
    private static volatile Config global;
    private static volatile Holder shared;
    private final Map<Long, Runnable> timers = new HashMap<>();
    private final Map<String, String> waiting = new HashMap<>();
    private final Map<String, String> cache = new HashMap<>();
    private final Map<String, Integer> counters = new ConcurrentHashMap<>();
    private final Map<String, Integer> totals = new ConcurrentHashMap<>();
    private final List<String> log = new ArrayList<>();
    private final Set<String> pending = new HashSet<>();
    private final Object lock = new Object();
    private final Repository repository;
    private final Function<String, String> loader;
    private volatile Config config;
    private volatile List<String> names;
    private volatile Holder holder;
    private volatile Holder filled;
    private volatile int[] table;
    volatile Config open;
    private Config plain;
    private int lockedHits;
    private int thisHits;
    private int mixed;
    private int hits;

    Caches(Repository repository, Function<String, String> loader) {
        this.repository = repository;
        this.loader = loader;
    }

    Config config() {
        if (config == null) {
            synchronized (this) { // P
                if (config == null) {
                    config = repository.load();
                }
            }
        }
        return config;
    }

    static Config global(Repository source) {
        if (global == null) {
            synchronized (Caches.class) { // P
                if (global == null) {
                    global = source.load();
                }
            }
        }
        return global;
    }

    boolean claim(String name) {
        synchronized (pending) { // P
            if (pending.contains(name)) {
                return false;
            }
            pending.add(name);
            return true;
        }
    }

    void release(String name) {
        synchronized (pending) { // P
            pending.remove(name);
        }
    }

    void hit() {
        synchronized (lock) { // P
            lockedHits++;
        }
    }

    void onOwnClass() {
        synchronized (Caches.class) { // P
            classHits++;
        }
    }

    void onThis() {
        synchronized (this) { // P
            thisHits++;
        }
    }

    synchronized int thisHits() {
        return thisHits;
    }

    void countOnce(String key) {
        synchronized (counters) { // P
            if (!counters.containsKey(key)) {
                counters.put(key, 1);
            }
        }
    }

    Integer counter(String key) {
        return counters.get(key);
    }

    Config plainConfig() {
        if (plain == null) {
            synchronized (this) { // R
                if (plain == null) {
                    plain = repository.load();
                }
            }
        }
        return plain;
    }

    static void refresh(Map<String, Integer> fresh) {
        synchronized (states) { // R
            states = new ConcurrentHashMap<>(fresh);
        }
    }

    void cancel(long id) {
        synchronized (timers) { // R
            timers.remove(id);
        }
    }

    void schedule(long id, Runnable task) {
        timers.put(id, task);
    }

    void onKind(Kind kind) {
        synchronized (kind) { // R
            hits++;
        }
    }

    void onAnotherClass() {
        synchronized (String.class) { // R
            hits++;
        }
    }

    void reload() {
        synchronized (lock) { // R
            plain = repository.load();
        }
    }

    void onALocal() {
        Object guard = new Object();
        synchronized (guard) { // R
            hits++;
        }
    }

    void onAParameterNamedLikeTheLock(Object lock) {
        synchronized (lock) { // R
            hits++;
        }
    }

    void totalOnce(String key) {
        synchronized (totals) { // R
            if (!totals.containsKey(key)) {
                totals.put(key, 1);
            }
        }
    }

    void resetTotals() {
        totals.replaceAll((key, value) -> 0);
    }

    void append(String line) {
        synchronized (log) { // R
            log.add(line);
        }
    }

    List<String> lines() {
        return log;
    }

    boolean checkThenAct(String key, String value) {
        boolean absent;
        synchronized (this) { // R
            absent = !waiting.containsKey(key);
        }
        if (absent) {
            waiting.put(key, value);
        }
        return absent;
    }

    void underOneLock() {
        synchronized (lock) { // R
            mixed++;
        }
    }

    void underAnother() {
        synchronized (Caches.class) { // R
            mixed++;
        }
    }

    void staticUnderAnInstanceLock() {
        synchronized (this) { // R
            staticCount++;
        }
    }

    String throughAnInjectedLoader(String key) {
        synchronized (this) { // R
            return cache.computeIfAbsent(key, loader);
        }
    }

    List<String> names() {
        if (names == null) {
            synchronized (this) { // R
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
            synchronized (this) { // R
                if (open == null) {
                    open = repository.load();
                }
            }
        }
        return open;
    }

    Holder sharedOne() {
        if (shared == null) {
            synchronized (this) { // R
                if (shared == null) {
                    shared = new Holder();
                }
            }
        }
        return shared;
    }

    Holder half() {
        if (holder == null) {
            synchronized (this) { // R
                if (holder == null) {
                    holder = new Holder();
                    holder.count = 5;
                }
            }
        }
        return holder;
    }

    Holder filled() {
        if (filled == null) {
            synchronized (this) { // R
                if (filled == null) {
                    filled = new Holder();
                    fill(filled);
                }
            }
        }
        return filled;
    }

    private static void fill(Holder target) {
        target.count = 1;
    }

    int[] table() {
        if (table == null) {
            synchronized (this) { // R
                if (table == null) {
                    table = new int[4];
                    table[0] = 7;
                }
            }
        }
        return table;
    }
}
