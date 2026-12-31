package v;

import java.util.List;

class Members<T> {
    static final class Row {}

    record Pair(int left) {}

    enum Side { LEFT }

    void each(List<Row> rows, List<Pair> pairs, List<Side> sides) {
        rows.forEach(row -> {});
        pairs.forEach(pair -> {});
        for (var side : sides) {}
    }
}
