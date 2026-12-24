package n;

import java.util.ArrayList;
import java.util.List;

class InferredLoops {
    static <T> T id(T value) {
        return value;
    }

    void raw(List<List> rows) {
        for (var row : id(rows)) { }
        for (var row : new ArrayList<>(rows)) { }
    }
}
