package p;

import java.util.AbstractList;
import java.util.ArrayList;
import java.util.List;

public class Supers extends ArrayList implements Comparable, Iterable<List> {
    public int compareTo(Object other) {
        return 0;
    }

    public java.util.Iterator<List> iterator() {
        return null;
    }

    interface Many extends List, Comparable<Many> {}

    static class Fine extends AbstractList<String> {
        public String get(int index) {
            return null;
        }

        public int size() {
            return 0;
        }
    }

    record Pair(List first, List<String> second) {}

    enum Kind implements Comparable<Kind> {
        A
    }
}
