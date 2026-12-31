package p;

import org.junit.jupiter.api.Test;

public class Shapes {
    int a;
    { a = 1; }
    static { }
    enum E { A; int x; void m() { } int late; }
    int b;
    interface I { int F = 1; void m(); int G = 2; }
    int c;
    Runnable r = new Runnable() { public void run() { } int late; };
    Runnable r1 = (new Runnable() { public void run() { } }), r2 = null;
    ;
    void m() { }
    int d;
    Runnable s = (new Runnable() { public void run() { } });
    Object[] t = { new Object() { } };
    record R(int x) { static int y; void q() { } static int z; }
    @interface An { int v(); int K = 1; }

    int one(int x) {
        if (x > 1) return 1;
        Runnable q = () -> { if (x > 2) return; System.out.println(); return; };
        class L { int z() { if (x > 1) return 1; return 2; } }
        return 2;
    }

    void none(int x) {
        if (x > 1) return;
        x = 2;
    }

    void only(int x) {
        if (x > 1) { return; }
        return;
    }
}

class NoCtor { int a; }
class NoCtorStatic { static int a; static void b() { } }
class NoCtorEmpty { }
class NoCtorNested { static int a; class X { } }
class NoCtorInit { static int a; { } }
class WithCtor { WithCtor() { } }
abstract class AbstractNoCtor { abstract void m(); }
@Deprecated class Dep { int a; }
@lombok.Data class Lom { int a; }
class Outer {
    Outer() { }
    static class N { int a; }
    class M { int a; }
    interface J { class K { int a; } }
    void m() { class Loc { int a; } }
}
record Re() { }
enum En { }

class Thrower extends Base {
    Thrower() throws Exception { }
    void a() throws Exception { }
    void b() throws java.lang.Exception, RuntimeException { }
    void c() throws RuntimeException { }
    @Override void d() throws Exception { }
    void e() throws Exception { }
    @Test void f() throws Exception { }
    void setUp() throws Exception { }
    @org.junit.Before public void g() throws Exception { }
    @org.junit.jupiter.api.BeforeEach void h() throws Exception { }
}

class Base { void d() throws Exception { } void e() throws Exception { } }
interface Thr { void a() throws Exception; }
class Old extends junit.framework.TestCase {
    public void setUp() throws Exception { }
    public void tearDown() throws Exception { }
    public void testA() throws Exception { }
    void helper() throws Exception { }
    Old() throws Exception { }
}
