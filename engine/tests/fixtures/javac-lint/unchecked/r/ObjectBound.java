package r;

import java.util.Collection;
import java.util.List;
import java.util.Map;

public class ObjectBound {
    Object o;
    Collection<?> some;
    Collection<? extends Object> bounded;

    void casts() {
        List<? extends Object> list = (List<? extends Object>) o;
        List<? extends Object>[] lists = (List<? extends Object>[]) o;
        List<? extends Object> narrowed = (List<? extends Object>) some;
        List<?> plain = (List<?>) bounded;
        Map<?, ? extends Object> map = (Map<?, ? extends Object>) o;
    }

    Collection<? extends Object> converted(Collection raw) {
        Collection<? extends Object> kept = raw;
        return raw;
    }

    void varargs(Map<?, ? extends Object>... maps) {
    }
}
