package p;
import java.util.List;
import javax.annotation.CheckForNull;
import javax.annotation.Nonnull;
public class Generic {
    @CheckForNull static Object maybe() { return null; }
    interface I<T> { void put(@Nonnull T t); }
    interface N<T extends Number> { void put(@Nonnull T t); }
    interface L<T> { void put(@Nonnull T t); }
    abstract static class AB<T> { abstract void put(@Nonnull T t); }
    static class Impl implements I<String> { public void put(String s) {} }
    static class NImpl implements N<Integer> { public void put(Integer s) {} }
    static class LImpl implements L<List<String>> { public void put(List<String> s) {} }
    static class ABImpl extends AB<String> { void put(String s) {} }
    static class Open<X> implements I<X> { public void put(X s) {} }
    static class Deeper extends ABImpl { void put(String s) {} }
    void g1(Impl i) { i.put((String) maybe()); }
    void g2(NImpl i) { i.put((Integer) maybe()); }
    @SuppressWarnings("unchecked")
    void g3(LImpl i) { i.put((List<String>) maybe()); }
    void g4(ABImpl i) { i.put((String) maybe()); }
    void g5(Open<String> i) { i.put((String) maybe()); }
    void g6(Deeper i) { i.put((String) maybe()); }
}
