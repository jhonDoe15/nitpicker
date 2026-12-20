package r;

import java.util.List;
import java.util.Map;

public class ObjectBoundArrays {
    void casts(Object[] objects, Object... rest) {
        List<? extends Object>[] lists = (List<? extends Object>[]) objects;
        Map<? extends Object, ?>[] maps = (Map<? extends Object, ?>[]) objects;
        List<? extends Object>[] spread = (List<? extends Object>[]) rest;
    }
}
