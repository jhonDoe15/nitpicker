package p;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentMap;

/** The compiled methods the finding is named after. */
public class Names {
    private static final ConcurrentMap<String, List<String>> SHARED_STATIC = new ConcurrentHashMap<>();
    private final ConcurrentMap<String, List<String>> shared = new ConcurrentHashMap<>();

    static {
        List<String> value = new ArrayList<>();
        SHARED_STATIC.putIfAbsent("a", value);
        value.add("a");
    }

    {
        List<String> value = new ArrayList<>();
        shared.putIfAbsent("b", value);
        value.add("a");
    }

    Names() {
        List<String> value = new ArrayList<>();
        shared.putIfAbsent("c", value);
        value.add("a");
    }

    Names(int size) {
        this();
        List<String> value = new ArrayList<>(size);
        shared.putIfAbsent("d", value);
        value.add("a");
    }

    class Inner {
        void put(String key, List<String> value) {
            shared.putIfAbsent(key, value);
            value.add("a");
        }
    }

    void anonymous(String key, List<String> value) {
        new Object() {
            void put() {
                shared.putIfAbsent(key, value);
                value.add("a");
            }
        }.put();
    }

    static void inStaticMethod(String key, List<String> value) {
        SHARED_STATIC.putIfAbsent(key, value);
        value.add("a");
    }
}
