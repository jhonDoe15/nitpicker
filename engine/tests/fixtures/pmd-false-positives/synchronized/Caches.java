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
    private Config plain;
    private int lockedHits;
    private int thisHits;
    private int mixed;
    private int hits;
    private int pebbles;
    private int sparrows;
    private int spareCount;
    static final int ROOF = 9;
    int capHits;

    Caches(Repository repository, Function<String, String> loader) {
        this.repository = repository;
        this.loader = loader;
    }

    boolean claim(String name) {
        // safe; needs engine lock facts to suppress
        synchronized (pending) { // R
            if (pending.contains(name)) {
                return false;
            }
            pending.add(name);
            return true;
        }
    }

    void release(String name) {
        // safe; needs engine lock facts to suppress
        synchronized (pending) { // R
            pending.remove(name);
        }
    }

    void hit() {
        // safe; needs engine lock facts to suppress
        synchronized (lock) { // R
            lockedHits++;
        }
    }

    void onOwnClass() {
        // safe; needs engine lock facts to suppress
        synchronized (Caches.class) { // R
            classHits++;
        }
    }

    void onThis() {
        // safe; needs engine lock facts to suppress
        synchronized (this) { // R
            thisHits++;
        }
    }

    // safe; needs engine lock facts to suppress
    synchronized int thisHits() { // R
        return thisHits;
    }

    void countOnce(String key) {
        // safe; needs engine lock facts to suppress
        synchronized (counters) { // R
            if (!counters.containsKey(key)) {
                counters.put(key, 1);
            }
        }
    }

    Integer counter(String key) {
        return counters.get(key);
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

    void totalOnce(String key) {
        synchronized (totals) { // R
            if (!totals.containsKey(key)) {
                totals.put(key, 1);
            }
        }
    }

    void resetTotals() {
        totals.clear();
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

    void viaPebble() {
        synchronized (lock) { // R
            addPebble();
        }
    }

    private void addPebble() {
        pebbles++;
    }

    int peekPebbles() {
        return pebbles;
    }

    void viaSparrow() {
        // safe; needs engine lock facts to suppress
        synchronized (lock) { // R
            addSparrow();
        }
    }

    private void addSparrow() {
        sparrows++;
    }

    void bumpCap() {
        synchronized (lock) { // R
            capHits++;
        }
    }

    void underRoof() {
        // safe; needs engine lock facts to suppress
        synchronized (lock) { // R
            if (spareCount < ROOF) {
                spareCount++;
            }
        }
    }
}
