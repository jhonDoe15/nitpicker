package c;

import java.util.List;
import java.util.function.Consumer;
import java.util.stream.Stream;

class KeptAround {
    static class Box<V> {
        V get() {
            return null;
        }

        int size() {
            return 0;
        }
    }

    static class RawChild extends Box {
    }

    static class Generic<T> {
        static <E> void all(E... items) {
        }
    }

    static <T> T itself(T value) {
        return value;
    }

    void around(Box<String> typed, Box raw, List<RawChild> children, List list) {
        Stream.of(typed, raw).map(Box::get);
        children.forEach(Box::size);
        Object made = KeptAround.<List<String>>itself(list);
        Consumer<List<String>> all = Generic::all;
    }
}
