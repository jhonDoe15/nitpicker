package r;

import java.util.List;
import java.util.function.Function;

public class Bounds<E extends List<String>> {
    static class Box<T> {
        T value;
    }

    private E held;

    E mine() {
        return held;
    }

    int own() {
        return held.get(0).length() + mine().get(0).length() + this.mine().iterator().next().length();
    }

    <T> int unbounded(T item) {
        return item.toString().length();
    }

    <T extends Comparable<T>> int compared(T item, T other) {
        return item.compareTo(other);
    }

    <T extends List<String>> int generic(T item) {
        return item.get(0).trim().length();
    }

    <T extends U, U extends List<String>> int chained(T item) {
        return item.get(0).length();
    }

    <T extends Box<String>> int field(T box) {
        return box.value.length();
    }

    <T extends Object & Function<String, Integer>> int both(T item) {
        return item.apply("a").intValue() + item.hashCode();
    }

    @SuppressWarnings("unused")
    <T extends List<String>> T cast(Object value) {
        return (T) value;
    }
}
