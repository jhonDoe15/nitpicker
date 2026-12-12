package p;

import java.lang.reflect.Constructor;
import java.util.List;
import java.util.Map;
import java.util.function.Predicate;

public class Places {
    Object casts(Object value) throws Exception {
        Object found = getClass().getMethod("toString", (Class[]) null);
        Object nested = (List[][]) value;
        return found == null ? nested : null;
    }

    Class<List> literal = List.class;
    Class<Constructor> constructor = null;
    Class<? extends List> bounded = null;
    Object entries = Map.Entry[].class;
    Object created = new List[1];
    Object grid = new Map[1][2];
    List<List> inner = null;
    Map<String, List[]> arrays = null;

    static boolean empty(Predicate<List> test) {
        return test.test(null);
    }
}
