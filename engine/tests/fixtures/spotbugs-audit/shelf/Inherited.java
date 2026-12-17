package shelf;

import java.util.LinkedHashMap;

/** `Entry` here is the member type the class inherits from `Map`: no import names it. */
public class Inherited<K, V> extends LinkedHashMap<K, V> {
    @Override
    protected boolean removeEldestEntry(Entry<K, V> eldest) {
        return size() > 8;
    }
}
