import java.util.HashMap;
import java.util.HashSet;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.function.Supplier;

class Settings {
    private final Set<String> used = new HashSet<>();
    private final Map<String, Object> values = new HashMap<>();

    Object get(String key) {
        used.add(key);
        return values.get(key);
    }

    public Set<String> unused() {
        Set<String> keys = new HashSet<>(values.keySet());
        keys.removeAll(used);
        return keys;
    }
}

class Replaced extends Settings {
    private final Settings other = new Settings();

    @Override
    Object get(String key) {
        return other.get(key);
    }
}

class CallsSuper extends Settings {
    @Override
    Object get(String key) {
        Object found = super.get(key);
        return found == null ? "" : found;
    }
}

class CallsSuperFromHelper extends Settings {
    @Override
    Object get(String key) {
        return helper(key);
    }

    private Object helper(String key) {
        return super.get(key);
    }
}

class CallsSuperFromLambda extends Settings {
    @Override
    Object get(String key) {
        Supplier<Object> read = () -> super.get(key);
        return read.get();
    }
}

class Refuses extends Settings {
    @Override
    Object get(String key) {
        throw new UnsupportedOperationException(key);
    }
}

class TurnedOff extends Settings {
    @Override
    Object get(String key) {
        return null;
    }
}

class OverridesReader extends Settings {
    private final Settings other = new Settings();

    @Override
    Object get(String key) {
        return other.get(key);
    }

    @Override
    public Set<String> unused() {
        return other.unused();
    }
}

class Registry {
    private final Map<String, String> entries = new HashMap<>();

    void register(String name) {
        entries.put(name, name);
    }

    void registerAll(String name) {
        entries.put(name, "all");
    }

    public int size() {
        return entries.size();
    }
}

class KeepsThroughBase extends Registry {
    @Override
    void register(String name) {
        registerAll(name);
    }
}

class OwnStore extends Registry {
    private final Map<String, String> entries = new HashMap<>();

    @Override
    void register(String name) {
        entries.put(name, name);
    }
}

class Memo {
    private String cached;

    String value() {
        if (cached == null) {
            cached = "loaded";
        }
        return cached;
    }

    String twice() {
        if (cached == null) {
            cached = "loaded";
        }
        return cached + cached;
    }
}

class Lazy {
    private String cached;

    String value() {
        if (cached == null) {
            cached = "loaded";
        }
        return cached;
    }

    public int length() {
        return cached.length();
    }
}

class OwnLazy extends Lazy {
    private final Lazy other = new Lazy();

    @Override
    String value() {
        return other.value();
    }
}

class OwnValue extends Memo {
    private final String own = "own";

    @Override
    String value() {
        return own.trim();
    }
}

class Counter {
    private final AtomicInteger seen = new AtomicInteger();

    void accept(String item) {
        seen.incrementAndGet();
    }

    @Override
    public String toString() {
        return "seen " + seen;
    }
}

class QuietCounter extends Counter {
    @Override
    void accept(String item) {
        item.length();
    }
}

class Box<T> {
    private T last;

    void put(T item) {
        last = item;
    }

    public T last() {
        return last;
    }
}

class TextBox extends Box<String> {
    private final StringBuilder all = new StringBuilder();
    private String last;

    @Override
    void put(String item) {
        last = item;
        all.append(item);
    }
}

class HandsItselfOn extends Registry {
    @Override
    void register(String name) {
        Helpers.fill(this, name);
    }
}

class Helpers {
    static void fill(Registry registry, String name) {
        registry.registerAll(name);
    }
}

class SkipsOnPurpose extends Registry {
    private final Set<String> ignored = new HashSet<>();

    @Override
    void register(String name) {
        ignored.add(name);
    }
}

interface Closer {
    void shut();
}

class Resource implements Closer {
    private boolean shut;

    public void shut() {
        shut = true;
    }

    public boolean isShut() {
        return shut;
    }
}

abstract class Middle extends Resource implements Closer {}

class Pool extends Middle {
    private final Resource inner = new Resource();

    @Override
    public void shut() {
        inner.shut();
        super.shut();
    }
}

class Deferred extends Settings {
    private final Settings other = new Settings();

    @Override
    Object get(String key) {
        return other.get(key);
    }

    Object later(String key) {
        return super.get(key);
    }
}
