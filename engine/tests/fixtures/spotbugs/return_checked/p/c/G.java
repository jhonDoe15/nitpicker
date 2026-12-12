package p.c;

public class G {
    void a(H h) { h.jb(); }
    void b(H h) { h.rx(); }
    void c(H h) { h.own(); }
    void d() { new IllegalStateException(); new IllegalStateException(); }
    void e() {
        new IllegalStateException();
        new IllegalArgumentException();
        new IllegalStateException("x");
    }
    void f(H h) { h.jb(); h.jb(); }
    void g(H h) {
        h.jb();
        try { h.jb(); } catch (RuntimeException x) {
        }
    }
    Object k() { return new Object() { void m() { new IllegalStateException(); } }; }
    void l(H h) { h.generic("x"); }
    void m(H h) { h.ctorNotAnnotated(); }
}

class H {
    @org.jetbrains.annotations.CheckReturnValue int jb() { return 1; }
    @io.reactivex.annotations.CheckReturnValue int rx() { return 1; }
    @p.c.CheckReturnValue int own() { return 1; }
    @javax.annotation.CheckReturnValue <T> T generic(T t) { return t; }
    H ctorNotAnnotated() { return this; }
}
