import java.util.*;
public class Args {
    int size; int[] arr; Object o;
    static boolean ok(Object x) { return true; }
    static boolean okI(int x) { return true; }
    static boolean okL(long x) { return true; }
    static String fmt(Object x) { return ""; }
    boolean inst(Object x) { return true; }
    private boolean pinst(Object x) { return true; }
    public void a1(Object a) { assert size > 0 : fmt(a); }
    public void a2(Object a) { assert size > 0 && ok(a); }
    public void a3(Object a) { assert new Args().inst(a); }
    public void a4(Object a) { assert new ArrayList<Object>((Collection<Object>) a).isEmpty(); }
    public void a5(int a) { assert arr[a] > 0; }
    public void a6(int a) { assert (a & 1) == 0; }
    public void a7(int a) { assert a > 0L; }
    public void a8(int a) { assert okL(a); }
    public void a9(int a) { assert (size = a) > 0; }
    public void b1(long a) { assert (int) a > 0; }
    public void b2(int a) { assert -a > 0; }
    public void b3(int a) { assert ok(a); }
    public void b4(Object a) { assert inst(a); }
    public void b5(Object a) { assert pinst(a); }
    public void b6(Object a) { assert fmt(a) != null; }
    public void b7(Object a) { assert o == null || a != null; }
    public void b8(Object a) { assert o == a; }
    public void b9(int a) { if (size > 3) a = 3; assert a > 0; }
    public void c1(int a) { a++; assert a > 0; }
    public void c2(int a) { assert a > 0; a = 4; }
    public void c3(int a) { for (; a > 0; a--) { assert a > 0; } }
    public void c4(Object a) { if (a == null) return; assert ok(a); }
    public void c5(Object a) { Object b = null; if (size > 0) b = a; assert b != null; }
    public void c6(Object a) { Object b = size > 0 ? a : null; assert b != null; }
    public void c7(Object a) { Object b = (String) a; assert b != null; }
    public void c8(Object a) { o = a; assert o != null; }
    public void c9(Object a) { try { size = 1; } finally { assert a != null; } }
    public void d1(Object a) { try { size = 1; } catch (RuntimeException e) { assert a != null; } }
    public void d2(Object a) { synchronized (this) { assert a != null; } }
    public void d3(int a) { assert a > 0 : a; }
    public void d4(int a) { assert size > 0 : a; }
    public void d5(boolean a) { assert size > 0 == a; }
    public void d6(int a) { int b = a; b++; assert b > 0; }
    public void d7(Object... a) { assert a != null; }
    public void d8(String a) { assert a == "x"; }
    public void d9(String a) { assert Objects.equals(a, null); }
    public void e2(String a) { while (size > 0) { a = a.trim(); assert a != null; } }
    public void e3(String a) { while (size > 0) { assert a != null; a = a.trim(); } }
    public void e4(List<String> a) { assert a.stream().allMatch(x -> x != null); }
    public void e5(int a) { assert List.of(1, 2).contains(a); }
    public void e6(int a) { assert size > 0; if (a > 3) { size = 2; } }
    public void e7(int a) { assert size > 0; okI(a); }
    public void e8(int a) { assert size > 0 || size > 1; size = a; if (a > 0) return; }
    public void e9(Optional<String> a) { assert a.isPresent(); }
    public void f1(byte a) { assert a > 0; }
    public void f2(float a) { assert Float.isFinite(a); }
    public void f3(Object a) { assert Thread.holdsLock(a); }
    public void f4(Object a) { assert ("x" + a) != null; }
    public void f5(Object a) { assert a.hashCode() == a.hashCode(); }
    public void f6(Object a) { Object z; assert (z = a) != null; }
    public void f7(int a) { assert switch (a) { case 1 -> true; default -> false; }; }
    public void f8(Object a) { assert a instanceof String s && s.isEmpty(); }
    public void f9(boolean a) { assert a || size > 0; }
    public void g1(boolean a) { assert size > 0 || a; }
    public void g2(Object a) { Runnable r = new Runnable() { public void run() { assert a != null; } }; }
    public void g3(Object a, int b, long c, String d) { assert d != null; }
    public static class Pub { public void m(Object a) { assert a != null; } public Pub(int a) { assert a > 1; } }
    protected static class Pro { public void m(Object a) { assert a != null; } }
    public class Inn { public Inn(Object a) { assert a != null; } }
    public interface F { default void m(Object a) { assert a != null; } static void s(Object a) { assert a != null; } }
    public enum K { A(1); K(int a) { assert a > 0; } public void m(Object a) { assert a != null; } }
    public record R(Object a) { public R { assert a != null; } public void m(Object b) { assert b != null; } }
    public void h1(Integer a) { assert a == 3; }
    public void h2(Integer a) { int b = a; assert b == 3; }
    public void h3(Long a) { assert a.longValue() > 3; }
    public void h4(Long a) { assert a.intValue() > 3; }
    public void h5(Boolean a) { assert a; }
    public void h6(int a) { Integer b = a; assert b != null; }
    public void h7(Object a) { assert ((Object[]) a).length > 0; }
    public void h8(int a) { assert (char) a > 'a'; }
    public void h9(double a) { assert Math.abs(a) > 1; }
    public void i1(String a) { assert a != null && !a.isEmpty() : "x"; }
    public void i2(String a) { assert !(a == null); }
    public void i3(String a) { assert (a) != null; }
    public synchronized void i4(String a) { assert a != null; }
    public strictfp void i5(String a) { assert a != null; }
    @Override public boolean equals(Object a) { assert a != null; return true; }
}
class NotPub { public static class P { public void m(Object a) { assert a != null; } } }
