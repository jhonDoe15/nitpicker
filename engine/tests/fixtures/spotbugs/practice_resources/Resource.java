import java.net.URL;
public class Resource {
    URL a() { return getClass().getResource("a"); }
    URL b() { return this.getClass().getResource("a"); }
    Object c() { return getClass().getResourceAsStream("a"); }
    URL abs() { return getClass().getResource("/a"); }
    Object absStream() { return getClass().getResourceAsStream("/a"); }
    URL lit() { return Resource.class.getResource("a"); }
    URL var(String x) { return getClass().getResource(x); }
    URL local() { Class<?> c = getClass(); return c.getResource("a"); }
    URL other(Object o) { return o.getClass().getResource("a"); }
    URL loader() { return getClass().getClassLoader().getResource("a"); }
    URL concat(String x) { return getClass().getResource("a" + x); }
    URL concatAbs(String x) { return getClass().getResource("/a" + x); }
    static final String NAME = "a", ABS = "/a";
    URL constant() { return getClass().getResource(NAME); }
    URL constantAbs() { return getClass().getResource(ABS); }
    URL pub() { Object o = new Object(); return this.getClass().getResource("x"); }
    public URL pubm() { return getClass().getResource("a"); }
    private URL priv() { return getClass().getResource("a"); }
    final URL fin() { return getClass().getResource("a"); }
    Resource() { getClass().getResource("a"); }
    Object lambda() { Runnable r = () -> getClass().getResource("a"); return r; }
    void two() { getClass().getResource("a"); getClass().getResource("b"); }
    URL multi() {
        return getClass()
            .getResource("a");
    }
    static class Child extends Resource { }
}
class NoChild { Object a() { return getClass().getResource("a"); } }
final class Fin { Object a() { return getClass().getResource("a"); } }
abstract class Abs { Object a() { return getClass().getResource("a"); } }
class AbsChild extends Abs { }
class HasLocalChild { Object a() { return getClass().getResource("a"); } Object b() { return new HasLocalChild() { }; } }
enum En { A; Object a() { return getClass().getResource("a"); } }
enum EnBody { A { }; Object a() { return getClass().getResource("a"); } }
class Outer { class Inner { Object a() { return getClass().getResource("a"); } } static class SubInner { Object x() { return getClass().getResource("a"); } } class Deep extends SubInner {} }
interface Fc { default Object a() { return getClass().getResource("a"); } }
