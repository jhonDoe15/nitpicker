import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.NavigableSet;
import java.util.TreeMap;

public class TallyLeak {
    private final TreeMap<String, Integer> standings = new TreeMap<>();
    private final ArrayList<String> waitlist = new ArrayList<>();
    private final int bins[] = new int[4];
    private final int[][] sheet = new int[3][3];
    private final List<String> items = new ArrayList<>();
    private final HashMap<String, Integer> shared;

    TallyLeak(HashMap<String, Integer> shared) {
        this.shared = shared;
    }

    synchronized void add(String item) { // R
        items.add(item);
    }

    synchronized List<String> all() { // R
        return items;
    }

    synchronized void putShared(String key) { // R
        shared.put(key, 1);
    }

    synchronized void rank(String key) { // R
        standings.put(key, 1);
    }

    synchronized NavigableSet<String> keysBackward() { // R
        return standings.descendingKeySet();
    }

    synchronized void pushWaitlist(String item) { // R
        waitlist.add(item);
    }

    synchronized List<String> reversedItems() { // R
        return waitlist.reversed();
    }

    synchronized void fillBin(int i) { // R
        bins[i]++;
    }

    synchronized int[] binsOut() { // R
        return bins;
    }

    synchronized int[] sheetRow(int i) { // R
        return sheet[i];
    }

    synchronized void sheetSet(int i, int j) { // R
        sheet[i][j]++;
    }

    void sheetBlockSet(int i, int j) {
        synchronized (this) { // R
            sheet[i][j]++;
        }
    }
}
