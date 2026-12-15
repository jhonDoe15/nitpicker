import java.io.FileWriter;
import java.io.IOException;
import java.util.HashMap;
import java.util.Map;
import java.util.function.LongSupplier;

public class Breaker {
    private final LongSupplier clock;
    private final Map<String, Integer> counts = new HashMap<>();
    private final int max = 3;
    private int failures;
    private long openUntil;

    Breaker(LongSupplier clock) {
        this.clock = clock;
    }

    synchronized boolean isOpen() {
        return clock.getAsLong() < openUntil;
    }

    synchronized void recordFailure() {
        if (++failures >= max) {
            openUntil = clock.getAsLong() + 1000;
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
}
