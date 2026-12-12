package u;
import java.io.Serializable;
import java.util.*;
import java.util.function.Consumer;
public class Handed<T extends Comparable<T>, N extends Number> {
    Object o; List<String> ls; Collection<String> cs; T t; N n;
    void casts() {
        Object a = (List<String>) cs;
        a = (ArrayList<String>) ls;
        a = (T) n;
        a = (N) t;
        a = (Class<T>) o.getClass();
        a = (Serializable & Comparable<String>) o;
        a = (Iterable<String>) cs;
        a = (Set<String>) cs;
        a = (Deque<String>) ls;
    }
    void calls(List<String> s, Varargs<String> ds, Varargs<String> other, Map<String, Object> seed) {
        Raws.unsafe(s, s);
        ds.a("x", "y");
        ds.a();
        new Varargs<List<String>>(1, s, s);
        new Varargs<String>(1, "x");
        ds.b(new HashMap<String, Integer>());
        Consumer<List<String>> cc = other::cons;
        Map<String, Object> read = Gate.read(seed, Map.class);
        String name = t.toString();
    }
    static class B extends ArrayList { void z() { add(1); super.add(2); this.add(3); } }
    static class C implements Comparable { public int compareTo(Object o) { return 0; } }
    static class D extends Raws<String> { List raw() { return null; } }
    interface G { <Q> List<Q> g(); }
    static class H implements G { public List g() { return null; } }
    void rawCalls(List r, Map m, Raws a, List<String> s) {
        r.add("x");
        Raws.takes(r);
        Collections.sort(r);
        a.put("x");
        a.value = "y";
        a.items = s;
        new ArrayList(r);
        Set<String> set = new HashSet<>(r);
        m.put(1, 2);
        List<String> x = Raws.id(r);
        r.addAll(s);
        Comparable c = "a"; c.compareTo("b");
        Map.Entry e = null; e.setValue(1);
    }
}
