package c;

import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.Map;

interface Sink<T> {
    void put(T value);
    Sink<T> self(T value);
    <Y> Y generic(T value, Y other);
    default void all(List<T> values) {}
    static void names(List<String> names) {}
    int plain(int number);
}

class Box<T> {
    Box() {}
    Box(T value) {}
    Box(T value, int size) {}
    Box(List<String> names, String name) {}
    Box(int size) {}
    <Y> Box(Y other, T value, long size) {}
    void take(T value) {}
    void names(List<String> names) {}
    void size(int size) {}
    int count(T value) { return 1; }
    List<String> list(T value) { return null; }
    Runnable later(T value) {
        return new Runnable() {
            public void run() { Box.this.take(value); }
        };
    }

    static class Nest<Y> {
        Nest(Y value) {}
        static class Deep {
            Deep(List<String> names) {}
            static void take(List<String> names) {}
        }
    }
}

enum Shade {
    DARK;
    void take(List<String> names) {}
    static int count(List<String> names) { return 0; }
}

record Names(List<String> names) {
    static void take(Collection<String> names) {}
}

class Plain {
    Plain(Collection<Integer> numbers) {}
    int count(List<String> names) { return 1; }
    void both(Map<String, List<String>> groups, List<String> names) {}
    <Y> void any(Y value) {}
    static void classes(Class<?> any, Class<? extends Number> number) {}
    List<String> same(List<String> names) { return names; }
    void objects(Object... values) {}
    void array(List<String>[] lists) {}
    <Y> void inferred(List<Y> values) {}
    <Y> Y first(List<Y> values) { return null; }
    void spread(List<String>... lists) {}
}

class Child extends Box<String> {
    Child(List names) { super(names, "s"); }
    Child(Object any) { this(new ArrayList()); }
}
