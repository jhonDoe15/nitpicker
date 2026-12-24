package c;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

class Open<K, V> {
    Plain plain;
    List raw;
    Object o;

    void erased() { o = plain.same(raw); }
    void inferred() { plain.inferred(raw); }
    void result() { o = plain.first(raw); }
    void sorted() { Collections.sort(raw); }
    void diamond() { o = new ArrayList<>(raw); }
    void parentheses() { plain.count((raw)); }
    void branches() { plain.count(o == null ? raw : null); }
    void lambda() { raw.forEach(one -> {}); }
    void anonymous() { o = new Box("s") {}; }
    void sideways(Q<K, V> both) { o = (W<K>) both; }
}
