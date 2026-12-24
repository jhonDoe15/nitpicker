package n;

import java.util.ArrayList;
import java.util.Iterator;
import java.util.List;

class InferredLoops {
    static <T> T id(T value) {
        return value;
    }

    static class Rows<T> implements Iterable<List> {
        public Iterator<List> iterator() {
            return null;
        }
    }

    static class RawRows extends Rows {
    }

    void below(RawRows rows) {
        for (var row : rows) { }
    }

    void raw(List<List> rows) {
        for (var row : id(rows)) { }
        for (var row : new ArrayList<>(rows)) { }
    }
}
