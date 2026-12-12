package r;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

public class Answered {
    Object o;

    List<? extends Object> unbounded(List raw) {
        List<? extends Object> kept = raw;
        Map<?, ? extends Object> map = (Map<?, ? extends Object>) o;
        return kept;
    }

    List<String> branch(boolean b, List raw) {
        return b
            ? new ArrayList<String>()
            : raw;
    }

    void loop(List raw) {
        for (Object item : raw) {
            o = item;
        }
    }

    void unboundedVarargs(List<? extends Object>... lists) {
    }

    /** @deprecated old */
    /** second */
    void twice() {
    }

    strictfp Answered() {
    }
}
