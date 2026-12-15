import java.util.ArrayList;
import java.util.List;

public class Tally {
    private final Object guard = new Object();
    private final List<String> entries = new ArrayList<>();
    private int count;
    private int marks;

    synchronized void inc() { // P
        this.count++;
    }

    synchronized int count() { // P
        return count;
    }

    void record(String entry) {
        synchronized (guard) { // P
            entries.add(entry);
            marks++;
        }
    }

    int entryCount() {
        synchronized (guard) { // P
            return entries.size() + marks;
        }
    }
}
