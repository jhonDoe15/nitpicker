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

class Renderer {
    private int renders;

    void render() {
        renders++;
    }

    public int renderCount() {
        return renders;
    }
}

class Group extends Renderer {
    private final Renderer child = new Renderer();

    @Override
    void render() {
        child.render();
    }
}

class Lines {
    private int size;

    void add(String line) {
        size = size + 1;
    }

    void addQuietly() {
        size++;
    }

    public int size() {
        return size;
    }
}

class Logged extends Lines {
    private final Lines log = new Lines();

    @Override
    void add(String line) {
        addQuietly();
        log.add(line);
    }
}

class Source {
    private int reads;

    Object get() {
        reads = reads + 1;
        return "";
    }

    public int reads() {
        return reads;
    }
}

class Supplied extends Source {
    private final Supplier<Object> supplier = () -> "";

    @Override
    Object get() {
        return supplier.get();
    }
}

class Pager {
    private String title;

    void open(String name) {
        title = name;
    }

    public int titleLength() {
        return title.length();
    }
}

class NumberedPager extends Pager {
    private int title;

    @Override
    void open(String name) {
        title = name.length();
    }
}

class Holder {
    Audience target;

    void invite(String name) {
        target.seat(name);
    }
}

class Audience {
    private final Set<String> seats = new HashSet<>();

    void invite(String name) {
        seats.add(name);
    }

    void seat(String name) {
        seats.add(name);
    }

    public int seated() {
        return seats.size();
    }
}

class ViaHolder extends Audience {
    private final Holder holder = new Holder();

    @Override
    void invite(String name) {
        holder.target = this;
        holder.invite(name);
    }
}

class Hits {
    private int count;

    void hit() {
        count = count + 1;
    }

    public int count() {
        return count;
    }
}

abstract class Passing extends Hits {
    final Hits delegate = new Hits();

    @Override
    void hit() {
        delegate.hit();
    }
}

class Complete extends Passing {
    @Override
    public int count() {
        return delegate.count();
    }
}

class Shelf<T> {
    private final Set<T> items = new HashSet<>();

    void stock(T item) {
        items.add(item);
    }

    public int stocked() {
        return items.size();
    }
}

class Pantry extends Shelf<String> {
    private final Shelf<String> back = new Shelf<>();

    @Override
    void stock(String item) {
        back.stock(item);
    }
}

class Hidden {
    private final Set<String> names = new HashSet<>();

    void admit(String name) {
        names.add(name);
    }

    public int admitted() {
        return names.size();
    }
}
