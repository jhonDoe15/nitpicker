package p;
import java.util.*;
import java.util.concurrent.*;
import java.util.function.*;
public class A {
    interface Handler<T> { void handle(T t) throws Exception; default void d() throws Exception {} static void s() throws Exception {} }
    interface Conv<S, T> { T convert(S s) throws Exception; }
    static class H implements Handler<String> { public void handle(String s) throws Exception {} public void d() throws Exception {} }
    static class C implements Conv<String, Integer> { public Integer convert(String s) throws Exception { return 1; } }
    static abstract class GBase<T> { abstract void take(T t, List<T> l) throws Exception; abstract T[] arr() throws Exception; }
    static class G extends GBase<String> { void take(String t, List<String> l) throws Exception {} String[] arr() throws Exception { return null; } }
    enum E { X { void f() throws Exception {} }; void f() throws Exception {} void g() throws Exception {} }
    record R(int a) { R { if (a < 0) throw new RuntimeException(); } void f() throws Exception {} }
    void anon() { new Handler<Integer>() { public void handle(Integer i) throws Exception {} }; }
    void local() { class L { void f() throws Exception {} } }
    static class Ex extends Exception {}
    static abstract class Ab { abstract void m() throws Exception; native void n() throws Exception; }
    static class Ab2 extends Ab { void m() throws Exception {} }
    void callsStatic() throws Exception { Handler.s(); }
    void callsDefault(H h) throws Exception { h.d(); }
    void callsIface(Handler<String> h) throws Exception { h.handle("x"); }
    void callsGenericBound(Conv<String, Integer> c) throws Exception { c.convert("x"); }
    void tw() throws Exception { try (AutoCloseable a = () -> {}) {} }
    void tw2(java.io.InputStream in) throws Exception { try (in) {} }
    void ctor() throws Exception { new java.io.FileInputStream("x"); }
    void constant() throws Exception { if (false) { new H().d(); } }
    static final boolean DEBUG = false;
    void constant2() throws Exception { if (DEBUG) { new H().d(); } }
    void nested() throws Exception { Runnable r = () -> { try { new H().d(); } catch (Exception e) {} }; }
    void sneaky() throws Exception { throw new Exception(); }
    void rethrow() throws Exception { try { System.out.println(); } catch (RuntimeException e) { throw e; } }
    void wrap() { try { new H().d(); } catch (Exception e) { throw new RuntimeException(e); } }
    void wrapSwitch(int x) { switch (x) { case 1 -> throw new RuntimeException(); default -> {} } }
    String expr(int x) { return switch (x) { case 1 -> "a"; default -> throw new RuntimeException(); }; }
}
