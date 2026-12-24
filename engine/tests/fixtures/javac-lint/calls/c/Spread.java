package c;

import java.util.ArrayList;
import java.util.List;

class Many<T> {
    Many(List<? super T>... lists) {}
    Many(int size, T... values) {}
    void values(T... values) {}
    void lists(List<? extends T>... lists) {}
    static <Y> void any(Y... values) {}
}

class Some<T> extends Many<T> {
    Some(List<? super T>[] lists) { super(lists); }
    Some(List<? super T> one, List<? super T> other) { super(one, other); }
    Some(T value) { this(value, null); }
    Some(T value, Object other) {
        super(1, value);
    }
    Some(int size) { super(); }
    Some(long size) { super(1); }
}

class Lists extends Many<List<String>> {
    Lists(List<String> list) {
        super(3, list);
        values();
        values(null, null);
        super.values(null, null);
    }
}

class Texts extends Many<String> {
    Texts(String text) {
        super(3, text);
        values("a");
        lists(new ArrayList<String>());
        lists();
        lists((List<String>) null);
    }
}

enum Level {
    LOW(1), HIGH(new Object());
    Level(Object... values) {}
}

class Spread<K> {
    Many<K> many;
    Many<List<K>> lists;
    Many<String> texts;

    void calls(K key, List<K> list, K[] keys, Lists nested, Texts named) {
        many.values(key);
        many.values(keys);
        many.values(key, key);
        many.lists(list);
        lists.values(list, list);
        texts.values("a");
        texts.lists(null, null);
        new Many<K>(list);
        new Many<K>(1, key);
        new Many<List<K>>(1, list);
        new Many<String>(1, "a");
        nested.values(null, null);
        named.values("s");
        named.lists(null, null);
        Many.any("a");
        this.many.values(
            key);
        new Many<K>
            (1, key);
    }
}
