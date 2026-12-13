package u;
import java.util.*;
public class Raws<T> {
    T value;
    List<T> items;
    void put(T t) {}
    static <X> X id(X x) { return x; }
    static <X> List<X> wrap(X x) { return null; }
    static void takes(List<String> l) {}
    @SafeVarargs static <X> void safe(X... xs) {}
    static <X> void unsafe(X... xs) {}
    static void strings(List<String>... ls) {}
    List raw() { return null; }
    void m(Object o, List r, Map m, Raws a) {
        List<String> s = r;
        s = new ArrayList();
        List<String> s2 = (List<String>) o;
        T t = (T) o;
        T[] arr = (T[]) new Object[3];
        Object v = a.value;
        List<String> f = raw();
        safe(s, s);
        strings(s);
        Iterator<String> it = r.iterator();
        r.size();
        r.get(0);
    }
    <Y> Y back(Object o) { return (Y) o; }
}
