import java.util.ArrayList;
import java.util.List;

public class Tally {
    private final Object guard = new Object();
    private final List<String> entries = new ArrayList<>();
    private int count;
    private int marks;

    // safe
    synchronized void inc() { // R
        this.count++;
    }

    // safe
    synchronized int count() { // R
        return count;
    }

    void record(String entry) {
        // safe
        synchronized (guard) { // R
            entries.add(entry);
            marks++;
        }
    }

    int entryCount() {
        // safe
        synchronized (guard) { // R
            return entries.size() + marks;
        }
    }
}
