package c;

import java.util.Collection;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.function.BiConsumer;
import java.util.function.Function;
import java.util.function.Supplier;
import java.util.stream.Collectors;

class Referenced {
    static class Box<V> {
        V value;

        V get() {
            return value;
        }

        void put(V next) {
            value = next;
        }

        static <X> Box<X> of(X next) {
            return new Box<>();
        }
    }

    void unbound(List<Box<String>> strings) {
        strings.stream().map(Box::get);
        BiConsumer<Box<String>, String> typed = Box::put;
    }

    void inferred(List<List<String>> nested) {
        nested.stream().flatMap(Collection::stream).map(Box::of);
        nested.stream().collect(Collectors.toCollection(LinkedHashSet::new));
        Supplier<Box<String>> made = Box::new;
    }
}
