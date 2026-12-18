package ledger;

import java.util.LinkedHashMap;

public class Window<K, V> extends LinkedHashMap<K, V> {
    private final int limit;

    public Window(int limit) {
        super(16, 0.75f, true);
        this.limit = limit;
    }

    @Override
    protected boolean removeEldestEntry(Entry<K, V> eldest) {
        return size() > limit;
    }
}
