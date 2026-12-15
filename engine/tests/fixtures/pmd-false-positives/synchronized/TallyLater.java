import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.Executor;

public class TallyLater {
    private final Object guard = new Object();
    private final List<Long> history = new ArrayList<>();
    private final Map<String, String> names = new HashMap<>();
    private int count;
    private int marks;

    synchronized void inc() { // R
        count++;
    }

    synchronized void resetLater(Executor pool) { // R
        pool.execute(() -> count = 0);
    }

    void mark() {
        synchronized (guard) { // R
            marks++;
        }
    }

    void clearLater(Executor pool) {
        synchronized (guard) { // R
            pool.execute(() -> marks = 0);
        }
    }

    synchronized Runnable bumper() { // R
        return () -> count++;
    }

    synchronized void saveAll(Repository repository) { // R
        history.forEach(repository::save);
    }

    synchronized void trimInline(String key) { // R
        names.computeIfAbsent(key, k -> k.trim());
    }
}
