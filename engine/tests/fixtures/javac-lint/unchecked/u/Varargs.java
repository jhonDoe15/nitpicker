package u;
import java.util.*;
public class Varargs<T> {
    Varargs(List<String>... ls) {}
    Varargs(int x, T... ts) {}
    void a(T... ts) {}
    <K, V> void b(Map<K, V>...
        maps) {}
    void c(List<?>... ok) {}
    void d(String[]... ok2) {}
    void e(T[]... arrs) {}
    void f(List<String>[] notVarargs) {}
    @SafeVarargs final void g(T... ts) {}
    void h(Class<? extends T>... cs) {}
    void i(final @Deprecated List<Integer>... li) {}
    interface I { void j(List<Long>... x); }
    record R(List<String>... parts) {}
    Runnable r = new Runnable() { public void run() {} void z(List<String>... q) {} };
    void calls(List<String> s, Varargs<String> ds) {
        a(null, null);
        ds.a(new String[0]);
        c(s, s);
        Arrays.asList(s, s);
        Collections.addAll(new ArrayList<List<String>>(), s, s);
        EnumSet.of(Thread.State.NEW, Thread.State.RUNNABLE, Thread.State.BLOCKED);
        g(null);
    }
    void cons(List<String>... x) {}
}
