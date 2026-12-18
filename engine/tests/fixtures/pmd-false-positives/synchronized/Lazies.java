import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

public class Lazies {
    private static volatile Config global;
    private static volatile Holder shared;
    private final Repository repository;
    private volatile Config config;
    private volatile List<String> names;
    private volatile Holder holder;
    private volatile Holder filled;
    private volatile Holder aliasedHolder;
    private volatile Holder sizedHolder;
    private volatile int[] table;
    private volatile Map<String, String> glossary;
    private volatile Map<String, String> annexes;
    volatile Config open;
    private Config plain;
    private int spareCount;

    Lazies(Repository repository) {
        this.repository = repository;
    }

    Config config() {
        if (config == null) {
            // safe; needs engine lock facts to suppress
            synchronized (this) { // R
                if (config == null) {
                    config = repository.load();
                }
            }
        }
        return config;
    }

    static Config global(Repository source) {
        if (global == null) {
            // safe; needs engine lock facts to suppress
            synchronized (Lazies.class) { // R
                if (global == null) {
                    global = source.load();
                }
            }
        }
        return global;
    }

    Config plainConfig() {
        if (plain == null) {
            synchronized (this) { // R
                if (plain == null) {
                    plain = repository.load();
                }
            }
        }
        return plain;
    }

    List<String> names() {
        if (names == null) {
            synchronized (this) { // R
                if (names == null) {
                    names = new ArrayList<>();
                    names.add("first");
                }
            }
        }
        return names;
    }

    Config openConfig() {
        if (open == null) {
            synchronized (this) { // R
                if (open == null) {
                    open = repository.load();
                }
            }
        }
        return open;
    }

    Holder sharedOne() {
        if (shared == null) {
            synchronized (this) { // R
                if (shared == null) {
                    shared = new Holder();
                }
            }
        }
        return shared;
    }

    Holder half() {
        if (holder == null) {
            synchronized (this) { // R
                if (holder == null) {
                    holder = new Holder();
                    holder.count = 5;
                }
            }
        }
        return holder;
    }

    Holder filled() {
        if (filled == null) {
            synchronized (this) { // R
                if (filled == null) {
                    filled = new Holder();
                    fill(filled);
                }
            }
        }
        return filled;
    }

    private static void fill(Holder target) {
        target.count = 1;
    }

    int[] table() {
        if (table == null) {
            synchronized (this) { // R
                if (table == null) {
                    table = new int[4];
                    table[0] = 7;
                }
            }
        }
        return table;
    }

    Holder withAlias() {
        if (aliasedHolder == null) {
            synchronized (this) { // R
                if (aliasedHolder == null) {
                    Holder madeHolder = new Holder();
                    aliasedHolder = madeHolder;
                    madeHolder.count = 5;
                }
            }
        }
        return aliasedHolder;
    }

    Holder withSpareWrite() {
        if (sizedHolder == null) {
            synchronized (this) { // R
                if (sizedHolder == null) {
                    sizedHolder = new Holder();
                    spareCount = 5;
                }
            }
        }
        return sizedHolder;
    }

    Map<String, String> glossary() {
        if (glossary == null) {
            synchronized (this) { // R
                if (glossary == null) {
                    glossary = loadGlossary();
                }
            }
        }
        return glossary;
    }

    void forgetGlossary() {
        glossary = null;
    }

    private Map<String, String> loadGlossary() {
        return new HashMap<>();
    }

    void putAnnex(String key, String value) {
        if (annexes == null) {
            synchronized (this) { // R
                if (annexes == null) {
                    annexes = new HashMap<>();
                }
            }
            annexes.put(key, value);
        }
    }
}
