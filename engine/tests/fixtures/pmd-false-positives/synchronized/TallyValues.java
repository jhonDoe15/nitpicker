import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;

public class TallyValues<K> {
    interface Listener {
        void heard();
    }

    interface Named {
        String name();
    }

    record Place(String street, int number) {}

    record Wrapped(Object inside) {}

    static final class Loud implements Named {
        public String name() {
            return "loud";
        }

        @Override
        public boolean equals(Object other) {
            return other instanceof Loud;
        }

        @Override
        public int hashCode() {
            return 1;
        }

        @Override
        public String toString() {
            return name();
        }
    }

    private final List<Object> items = new ArrayList<>();
    private final List<Listener> listeners = new ArrayList<>();
    private final List<Named> named = new ArrayList<>();
    private final Set<Object> seen = new HashSet<>();
    private final Map<Place, String> places = new HashMap<>();
    private final Map<Wrapped, String> wrapped = new HashMap<>();
    private final Map<K, String> keyed = new HashMap<>();
    private final Map<Kind, String> kinds = new HashMap<>();
    private final Map<String, Object> texts = new HashMap<>();
    private String last = "";

    // safe
    public synchronized void keep(Object item) { // R
        items.add(item);
    }

    // safe
    public synchronized boolean hasText(String text) { // R
        return items.contains(text) || texts.containsKey(text);
    }

    // safe
    public synchronized Object swap(String text, Object value) { // R
        return texts.put(text, value);
    }

    // safe
    public synchronized void forget(Listener listener) { // R
        listeners.remove(listener);
    }

    // safe
    public synchronized String at(Place place) { // R
        return places.get(place);
    }

    // safe
    public synchronized String of(Kind kind) { // R
        return kinds.getOrDefault(kind, "none");
    }

    // safe
    public synchronized void label(int number, long[] marks) { // R
        last = "n" + number + marks;
        last += Objects.toString(number);
    }

    // safe
    public synchronized boolean missing(Object item) { // R
        return Objects.isNull(item) && last.equals(item);
    }

    public synchronized boolean has(Object item) { // R
        return items.contains(item);
    }

    public synchronized void drop(Named item) { // R
        named.remove(item);
    }

    public synchronized void mark(Object item) { // R
        seen.add(item);
    }

    public synchronized String inside(Wrapped item) { // R
        return wrapped.get(item);
    }

    public synchronized String key(K item) { // R
        return keyed.get(item);
    }

    public synchronized String join(Object item) { // R
        return last + item;
    }

    public synchronized void append(Object item) { // R
        last += item;
    }

    public synchronized String text(Object item) { // R
        return Objects.toString(item);
    }

    public synchronized boolean same(Object item) { // R
        return Objects.equals(last, item);
    }

    public synchronized String formatted(Object item) { // R
        return "%s".formatted(item);
    }

    public synchronized String all() { // R
        return items.toString();
    }

    public synchronized boolean hasAll(List<Object> others) { // R
        return items.containsAll(others);
    }

    enum Mood {
        CALM;

        @Override
        public String toString() {
            return name() + System.lineSeparator();
        }
    }

    static final class Hashed {
        @Override
        public int hashCode() {
            return System.identityHashCode(this);
        }
    }

    private final Map<Thread, List<String>> threads = new HashMap<>();
    private final Set<Hashed> hashed = new HashSet<>();

    // safe
    public synchronized List<String> of(Thread thread) { // R
        return threads.get(thread);
    }

    // safe
    public synchronized String threads() { // R
        return threads.toString();
    }

    // safe
    public synchronized String kind(Kind kind) { // R
        return last + kind;
    }

    public synchronized String mood(Mood mood) { // R
        return last + mood;
    }

    public synchronized void hash(Hashed item) { // R
        hashed.add(item);
    }
}
