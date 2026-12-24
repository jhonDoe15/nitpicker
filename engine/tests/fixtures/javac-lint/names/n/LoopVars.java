package n;

import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.Map;
import java.util.Set;

class LoopVars<Q> {
    record Pair<A>(A a) {
    }

    static class Numbers<T extends Number> extends ArrayList<T> {
    }

    void raw(List<List> rows, List[] array, List<List[]> arrays, List<? extends List> bounded, Map<String, List> map, List<Map.Entry> entries, List<Pair> pairs) {
        for (var row : rows) {
            row.size();
        }
        for (var row : array) { }
        for (var row : arrays) { }
        for (var row : bounded) { }
        for (var row : map.values()) { }
        for (var row : entries) { }
        for (var row : pairs) { }
        for (final var row : rows) { }
        for (
            var row
                : rows) { }
        var one = rows.get(0);
        rows.forEach((var row) -> row.size());
    }

    void known(List<List> rows, List<Set<List>> inner, Map<String, List> map, List<Class<List>> classes, List<Class<Set<List>>> nested, List<Map<List, ? extends Set>> both, List<String> names, Q value) {
        for (var row : rows.get(0)) { }
        for (var row : inner) { }
        for (var row : map.entrySet()) { }
        for (var row : classes) { }
        for (var row : nested) { }
        for (var row : both) { }
        for (var row : names) { }
        for (var row : List.of(1, 2)) { }
    }

    void bounded(Numbers<?> any) {
        for (var number : any) {
            Number same = (Number) number;
        }
    }

    void bounds(List<? extends Number> upper, Collection<? super Integer> lower, List<?> any, Map<String, ? extends List<? extends Number>> lists) {
        for (var number : upper) {
            Number same = (Number) number;
        }
        for (var number : lower) {
            Object same = (Object) number;
        }
        for (var item : any) {
            Object same = (Object) item;
        }
        for (var list : lists.values()) {
            List<? extends Number> same = (List<? extends Number>) list;
        }
    }
}
