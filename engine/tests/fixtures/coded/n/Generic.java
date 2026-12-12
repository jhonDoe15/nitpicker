package n;

import java.util.Comparator;
import java.util.List;
import java.util.function.Function;

class ByList implements Comparator<List<String>> {
    public int compare(List<String> a, List<String> b) {
        return a.size() - b.size();
    }
}

class Counts implements Function<List<? extends Number>, String> {
    public String apply(List<? extends Number> a) {
        return a.toString();
    }
}
