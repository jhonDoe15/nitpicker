import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;

public class TallyLeak {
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
}
