package c;

import java.util.List;
import java.util.Map;

class Absorbed {
    static <T> T make(Class<T> kind) {
        return null;
    }

    static <T> void eat(Class<T> kind) {
    }

    static <T> Class<T> same(Class<T> kind) {
        return kind;
    }

    static <T> void pair(Class<T> kind, T value) {
    }

    static <T> T itself(T value) {
        return value;
    }

    static void anyClass(Class<?> kind) {
    }

    void passed(List raw, List<String> strings) {
        eat(List.class);
        Object made = make(List.class);
        List list = make(List.class);
        make(List.class).add("x");
        Class<List> kept = same(List.class);
        pair(List.class, strings);
        anyClass(Map.class);
        itself(raw).add(1);
    }
}
