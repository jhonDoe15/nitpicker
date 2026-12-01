package p;

import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentMap;
import java.util.concurrent.ConcurrentSkipListMap;

/** Which receivers and which value arguments count. */
public class Receivers {
    private final ConcurrentMap<String, List<String>> shared = new ConcurrentHashMap<>();
    private final ConcurrentHashMap<String, List<String>> hashed = new ConcurrentHashMap<>();
    private final ConcurrentSkipListMap<String, List<String>> sorted = new ConcurrentSkipListMap<>();
    private final Map<String, List<String>> plain = new HashMap<>();
    private List<String> kept;

    void concurrentMap(String key, List<String> value) {
        shared.putIfAbsent(key, value);
        value.add("a");
    }

    void concurrentHashMap(String key, List<String> value) {
        hashed.putIfAbsent(key, value);
        value.add("a");
    }

    void skipListMap(String key, List<String> value) {
        sorted.putIfAbsent(key, value);
        value.add("a");
    }

    void hashMapIsQuiet(String key, List<String> value) {
        plain.putIfAbsent(key, value);
        value.add("a");
    }

    void treeMapIsQuiet(TreeMap<String, List<String>> map, String key, List<String> value) {
        map.putIfAbsent(key, value);
        value.add("a");
    }

    void localValue(String key) {
        List<String> value = new java.util.ArrayList<>();
        shared.putIfAbsent(key, value);
        value.add("a");
    }

    void valueNeverReused(String key, List<String> value) {
        shared.putIfAbsent(key, value);
    }

    void newValueIsQuiet(String key) {
        shared.putIfAbsent(key, new java.util.ArrayList<>());
    }

    void constantIsQuiet(String key) {
        shared.putIfAbsent(key, Collections.emptyList());
    }

    void fieldIsQuiet(String key) {
        shared.putIfAbsent(key, kept);
        kept.add("a");
    }

    void keep(List<String> value) {
        kept = value;
    }

    void conditionalIsQuiet(String key, List<String> value, boolean flag) {
        shared.putIfAbsent(key, flag ? value : null);
        value.add("a");
    }

    void castValue(String key, Object value) {
        shared.putIfAbsent(key, (List<String>) value);
        ((List<String>) value).add("a");
    }

    List<String> resultUsedIsQuiet(String key, List<String> value) {
        List<String> previous = shared.putIfAbsent(key, value);
        value.add("a");
        return previous;
    }

    void resultTestedIsQuiet(String key, List<String> value) {
        if (shared.putIfAbsent(key, value) == null) {
            value.add("a");
        }
    }

    void lambdaIsQuiet(String key, List<String> value) {
        Runnable run = () -> {
            shared.putIfAbsent(key, value);
            value.add("a");
        };
        run.run();
    }

    void lambdaLocalIsQuiet(String key) {
        Runnable run = () -> {
            List<String> value = new java.util.ArrayList<>();
            shared.putIfAbsent(key, value);
            value.add("a");
        };
        run.run();
    }
}
