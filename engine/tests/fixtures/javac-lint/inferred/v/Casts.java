package v;

import java.util.*;
import java.util.function.*;

class Casts {
    static <T> T any() {
        return null;
    }

    static <T> T same(T value) {
        return value;
    }

    static <T> List<T> wrap(T value) {
        return null;
    }

    static <T extends Number> T number() {
        return null;
    }

    static <T> List<T> empty() {
        return null;
    }

    @SafeVarargs
    static <T> List<T> many(T... values) {
        return null;
    }

    <E> void m(Object o, List<?> wild, List<? extends Number> numbers, Class<?> kind, E element) {
        Object a = (String) any();
        Object b = (List<String>) any();
        Object c = (List<String>) same(o);
        Object e = (List<String>) (Object) wrap(o);
        Object f = (String) same("x");
        Object g = (List<Object>) wrap(o);
        Object h = (Map<String, Object>) Objects.requireNonNull(o);
        Object i = (E) Objects.requireNonNull(o);
        Object j = (Integer) number();
        Object l = (Collection<String>) many("a", "b");
        Object p = (List<String>) same(wild);
        Object q = (List<Integer>) same(numbers);
        Object r = (Class<String>) same(kind);
        Object s = (E) same(element);
        Object t = (Object) same(o);
        Object u = (CharSequence) same("x");
        Object v = (List<E>) many(element);
        Object w = (Comparable<String>) many("a").get(0);
        Object x = (int) same(1);
        Object y = (long) same(1);
        Object z = (Function<String, String>) same((Function<String, String>) null);
        Object za = (List<? extends Number>) many(1, 2);
        Object zb = (List<?>) wrap(o);
        Object zc = (Object[]) many(o).toArray();
    }
}
