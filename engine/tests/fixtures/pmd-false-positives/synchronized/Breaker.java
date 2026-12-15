import java.io.FileWriter;
import java.io.IOException;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import java.util.function.Function;
import java.util.function.LongSupplier;
import java.util.function.Supplier;

public class Breaker extends Base {
    private final Map<String, Integer> counts = new HashMap<>();
    private final List<Long> history = new ArrayList<>();
    private final Map<String, Integer> shared;
    private final int max = 3;
    private final Map<String, String> names = new HashMap<>();
    private final Function<String, String> loader;
    private final Set<String> berths = new HashSet<>();
    private static int lanterns;
    int quills;
    private int failures;
    private long openUntil;
    private int strides;
    private int rungs;
    private int marbles;

    Breaker(Map<String, Integer> shared, Function<String, String> loader) {
        this.shared = shared;
        this.loader = loader;
    }

    // safe; needs engine lock facts to suppress
    synchronized boolean isOpen() { // R
        return System.currentTimeMillis() < openUntil;
    }

    // safe; needs engine lock facts to suppress
    synchronized void recordFailure() { // R
        if (++failures >= max) {
            openUntil = System.currentTimeMillis() + 1000;
            history.add(openUntil);
        }
    }

    // safe; needs engine lock facts to suppress
    synchronized void count(String key) { // R
        counts.put(key, counts.getOrDefault(key, 0) + 1);
        bump();
    }

    private void bump() {
        failures++;
    }

    synchronized void save(String path) throws IOException { // R
        try (FileWriter out = new FileWriter(path)) {
            out.write(String.valueOf(failures));
        }
    }

    synchronized void store(Repository repository) { // R
        repository.save(failures);
    }

    synchronized void throughAHelper(Repository repository) { // R
        persist(repository);
    }

    private void persist(Repository repository) {
        repository.save(openUntil);
    }

    synchronized long fromASupplier(LongSupplier source) { // R
        return source.getAsLong();
    }

    synchronized void toAMapFromOutside(String key) { // R
        shared.put(key, 1);
    }

    synchronized void throughAnOverridableMethod() { // R
        step();
    }

    protected void step() {
        strides++;
    }

    synchronized void throughAnInheritedOverload() { // R
        note(failures);
    }

    private void note(String text) {
        counts.put(text, 0);
    }

    synchronized String throughAnInjectedLoader(String key) { // R
        return names.computeIfAbsent(key, loader);
    }

    synchronized String throughASuppliedFallback(String value, Supplier<String> fetch) { // R
        return Optional.ofNullable(value).orElseGet(fetch);
    }

    synchronized boolean reserveBerth(String berth) { // R
        if (berths.contains(berth)) {
            return false;
        }
        berths.add(berth);
        return true;
    }

    void freeBerth(String berth) {
        berths.remove(berth);
    }

    synchronized void addQuill() { // R
        quills++;
    }

    synchronized void lightLantern() { // R
        lanterns++;
    }

    synchronized void climbRung() { // R
        nextRung();
    }

    private void nextRung() {
        rungs++;
    }

    int rungCount() {
        return rungs;
    }

    // safe; needs engine lock facts to suppress
    synchronized void addMarble() { // R
        nextMarble();
    }

    private void nextMarble() {
        marbles++;
    }

    // safe; needs engine lock facts to suppress
    synchronized int marbles() { // R
        return marbles;
    }

    synchronized void raiseLevel() { // R
        parentLevel++;
    }

    void raiseUnderLock() {
        synchronized (this) { // R
            parentLevel++;
        }
    }
}
