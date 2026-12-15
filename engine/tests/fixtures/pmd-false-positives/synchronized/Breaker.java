import java.io.FileWriter;
import java.io.IOException;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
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
    private int failures;
    private long openUntil;

    Breaker(Map<String, Integer> shared, Function<String, String> loader) {
        this.shared = shared;
        this.loader = loader;
    }

    synchronized boolean isOpen() {
        return System.currentTimeMillis() < openUntil;
    }

    synchronized void recordFailure() {
        if (++failures >= max) {
            openUntil = System.currentTimeMillis() + 1000;
            history.add(openUntil);
        }
    }

    synchronized void count(String key) {
        counts.merge(key, 1, Integer::sum);
        bump();
    }

    private void bump() {
        failures++;
    }

    synchronized void save(String path) throws IOException {
        try (FileWriter out = new FileWriter(path)) {
            out.write(String.valueOf(failures));
        }
    }

    synchronized void store(Repository repository) {
        repository.save(failures);
    }

    synchronized void throughAHelper(Repository repository) {
        persist(repository);
    }

    private void persist(Repository repository) {
        repository.save(openUntil);
    }

    synchronized long fromASupplier(LongSupplier source) {
        return source.getAsLong();
    }

    synchronized void throughAMethodReference(Repository repository) {
        history.forEach(repository::save);
    }

    synchronized void toAMapFromOutside(String key) {
        shared.put(key, 1);
    }

    synchronized void throughAnOverridableMethod() {
        step();
    }

    protected void step() {
        failures++;
    }

    synchronized void throughAnInheritedOverload() {
        note(failures);
    }

    private void note(String text) {
        counts.put(text, 0);
    }

    synchronized String throughAnInjectedLoader(String key) {
        return names.computeIfAbsent(key, loader);
    }

    synchronized String throughASuppliedFallback(String value, Supplier<String> fetch) {
        return Optional.ofNullable(value).orElseGet(fetch);
    }

    synchronized void throughAnInlineLambda(String key) {
        names.computeIfAbsent(key, k -> k.trim());
    }
}
