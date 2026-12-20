package p;
import java.util.*;
import java.util.function.*;
public class A {
    int v = check(); 
    { if (v < 0) throw new RuntimeException("init"); }
    A() {}
    A(int x) { }
    A(String s) { this(); }
    static int check() { return 1; }
    Supplier<Object> s = () -> { throw new RuntimeException(); };
    void two() { if (v > 1) throw new RuntimeException(); if (v > 2) throw new RuntimeException(); }
    void sameLine() { if (v > 1) throw new RuntimeException(); else throw new RuntimeException(); }
    void wrapped(Exception e) { throw new RuntimeException(e); }
    void viaField() { throw ERR; }
    static final RuntimeException ERR = new RuntimeException();
    void viaParam(RuntimeException e) { throw e; }
    void viaArr(RuntimeException[] es) { throw es[0]; }
    void viaList(List<RuntimeException> es) { throw es.get(0); }
    void viaMethodGeneric(Function<String, RuntimeException> f) { throw f.apply("x"); }
    void local() { RuntimeException e = new RuntimeException(); e.addSuppressed(new Exception()); throw e; }
    void localParam(RuntimeException p) { RuntimeException e = p; throw e; }
    void localNull(boolean b) { RuntimeException e = null; if (b) e = new IllegalStateException(); throw e; }
    void catchRt() { try { two(); } catch (RuntimeException e) { throw e; } }
    void forEachLoop(List<RuntimeException> l) { for (RuntimeException e : l) throw e; }
    enum E { X; void f() { throw new RuntimeException(); } }
    interface I { default void f() { throw new RuntimeException(); } }
    void lambdas() { Runnable a = () -> { throw new RuntimeException(); }; Runnable b = () -> { throw new RuntimeException(); }; }
}
