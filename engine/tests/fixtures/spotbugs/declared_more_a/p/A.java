package p;
import java.util.*;
import java.util.concurrent.*;
import java.util.function.*;
public class A {
    interface Callback<T> { T call() throws Exception; }
    static class Base { void run() throws Exception {} Object get(List<String> l) throws Exception { return null; } }
    static class Sub extends Base {
        @Override void run() throws Exception {}
        @Override Object get(List<String> l) throws Exception { return null; }
    }
    static class Impl implements Callable<String> {
        public String call() throws Exception { return "x"; }
    }
    static class Impl2 implements Callback<Integer> {
        public Integer call() throws Exception { return 1; }
    }
    static class Imp3 implements AutoCloseable { public void close() throws Exception {} }
    void useCallable(Callable<String> c) throws Exception { c.call(); }
    void lambdaOnly() throws Exception { Runnable r = () -> {}; r.run(); }
    void inLambda() throws Exception { Callable<String> c = () -> "x"; c.call(); }
    void ref() throws Exception { Callable<String> c = this::toString; }
    void future(Future<String> f) throws Exception { f.get(); }
    void viaOverload(Object o) throws Exception { over("x"); }
    void over(Object o) throws Exception {}
    void over(String s) {}
    void viaOverload2() throws Exception { over((Object) "x"); }
    void varargs() throws Exception { va(1, 2); }
    void va(int... xs) throws Exception {}
    void reflect() throws Exception { Class.forName("x").getDeclaredConstructor().newInstance(); }
    void thread() throws Throwable { Thread.sleep(1); }
    void throwsBoth() throws Throwable, Exception { }
    void inner() throws Exception { new Object() { void f() throws Exception { va(); } }; }
    A() throws Exception { this(1); }
    A(int x) throws Exception { va(); }
    void rt(boolean b) {
        RuntimeException e = b ? new IllegalStateException() : new IllegalArgumentException();
        throw e;
    }
    void rt2(Exception ex) {
        try { va(); } catch (IllegalStateException | IllegalArgumentException e) { throw e; } catch (Exception e2) { throw new RuntimeException(e2); }
    }
    void rt3(Supplier<RuntimeException> s) { throw s.get(); }
    <X extends RuntimeException> void rt4(X x) { throw x; }
    void rt5(Optional<String> o) { o.orElseThrow(() -> new RuntimeException("a")); }
    void rt6() { Runnable r = () -> { throw new RuntimeException(); }; }
    void rt7(Object o) { throw (RuntimeException) o; }
    void rt8(boolean a, boolean b) { throw a ? new RuntimeException() : b ? new RuntimeException() : new RuntimeException(); }
    static { if (System.nanoTime() < 0) throw new RuntimeException(); }
    { if (System.nanoTime() < 0) throw new RuntimeException(); }
    void rt9() { RuntimeException e; if (System.nanoTime()>0) e = new IllegalStateException(); else e = new RuntimeException(); throw e; }
    void rt10() { RuntimeException e = new IllegalStateException(); throw e; }
}
