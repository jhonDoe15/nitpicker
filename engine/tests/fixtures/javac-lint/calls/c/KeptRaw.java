package c;

import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.Map;
import java.util.function.BiConsumer;
import java.util.function.Function;
import java.util.stream.Stream;

class KeptRaw {
    static class Box<V> {
        V value;

        V get() {
            return value;
        }

        void put(V next) {
            value = next;
        }
    }

    static <T> void sequence(Collection<T> values) {
    }

    void kept(List raw, List<Box> raws, Stream<Map.Entry> entries) {
        sequence(raw);
        raws.stream().map(Box::get);
        entries.map(Map.Entry::getKey);
        BiConsumer<Box, Object> untyped = Box::put;
        Function<Collection, List<String>> copied = ArrayList::new;
    }
}
