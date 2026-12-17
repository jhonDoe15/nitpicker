package shelf;

import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Map.Entry;

public class Recent {
    public static class Bounded<K, V> extends LinkedHashMap<K, V> {
        private final int limit;

        public Bounded(int limit) {
            this.limit = limit;
        }

        @Override
        protected boolean removeEldestEntry(Entry<K, V> eldest) {
            return size() > limit;
        }
    }

    static final class Qualified<K, V> extends LinkedHashMap<K, V> {
        @Override
        protected boolean removeEldestEntry(Map.Entry<K, V> eldest) {
            return size() > 16;
        }
    }
}
