package p;
import javax.annotation.CheckForNull;
import javax.annotation.Nullable;
@javax.annotation.ParametersAreNonnullByDefault
public class Defaults {
    @CheckForNull static Object maybe() { return null; }
    void t(Object o) {}
    void u(@Nullable Object o) {}
    void w(@CheckForNull Object o) {}
    void sp(@org.springframework.lang.Nullable Object o) {}
    static void st(Object o) {}
    Defaults(Object o) {}
    static class Nest { void t(Object o) {} }
    void c1() { t(maybe()); }
    void c2() { u(maybe()); }
    void c3() { w(maybe()); }
    void c4() { sp(maybe()); }
    void c5() { st(maybe()); }
    void c6() { new Defaults(maybe()); }
    void c7(Nest n) { n.t(maybe()); }
    void c8(Own o) { o.t(maybe()); }
    void c9(Params p) { p.t(maybe()); }
    @edu.umd.cs.findbugs.annotations.ReturnValuesAreNonnullByDefault
    static class R {
        Object a() { return maybe(); }
        @Nullable Object b() { return maybe(); }
        static Object c() { return maybe(); }
        Object d() { return ""; }
        void e() { if (d() == null) { System.out.println(); } }
    }
    @q.AllNonnull
    static class Own {
        void t(Object o) {}
        Object a() { return maybe(); }
    }
    @q.ParamsOnly
    static class Params {
        void t(Object o) {}
        Object a() { return maybe(); }
    }
}
