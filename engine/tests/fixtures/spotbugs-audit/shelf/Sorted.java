package shelf;

import java.util.TreeMap;

/** A `TreeMap` subclass: `Entry` is `Map.Entry` here too, and `put` and `compareTo` get bridge methods. */
public class Sorted extends TreeMap<String, Integer> implements Comparable<Sorted> {
    @Override
    public Entry<String, Integer> firstEntry() {
        return super.firstEntry();
    }

    @Override
    public Integer put(String key, Integer value) {
        return super.put(key.trim(), value);
    }

    @Override
    public int compareTo(Sorted other) {
        return Integer.compare(size(), other.size());
    }

    public Entry<String, Integer> lastOf(Sorted.Entry<String, Integer> fallback) {
        Entry<String, Integer> last = lastEntry();
        return last == null ? fallback : last;
    }
}
