package n;

import java.util.List;

class InferredVars {
    <T> T id(T value) {
        return value;
    }

    void generic(List raw) {
        var same = id(raw);
        same.add("x");
        List<String> back = same;
    }
}
