package p;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.springframework.boot.ApplicationArguments;
import org.springframework.boot.ApplicationRunner;

class Lists implements ApplicationRunner {
    private static final Set<String> DENY = new HashSet<>();
    private static final Map<String, Integer> CODES = new HashMap<>();
    private static final List<String> NAMES = new ArrayList<>();
    private static final List<String> LAZY = new ArrayList<>();
    private static final List<String> HANDED = new ArrayList<>();

    static {
        load();
    }

    private static void load() {
        DENY.addAll(List.of("a", "b"));
        HANDED.add("c");
        fill(HANDED);
    }

    @Override
    public void run(ApplicationArguments arguments) {
        CODES.put("ok", 200);
    }

    void configure() {
        NAMES.add("first");
    }

    static boolean denied(String value) {
        return DENY.contains(value) || CODES.containsKey(value);
    }

    static List<String> lazy() {
        if (LAZY.isEmpty()) {
            LAZY.add("late");
        }
        return List.copyOf(LAZY);
    }

    private static void fill(List<String> target) {
    }

    public static final Set<String> OPEN = new HashSet<>();

    static {
        OPEN.add("x");
    }
}
