package p;
import java.util.*;
import java.util.function.*;
public class A<T> {
    T[] items;
    T[] gen() { return null; }
    byte[] bytes(boolean b) { if (b) return null; return new byte[0]; }
    String[][] two() { return null; }
    Object obj() { return null; }
    Object arrAsObj() { return (Object) null; }
    String[] tern(boolean b, String[] a) { return b ? a : null; }
    String[] tern2(boolean b, String[] a) { return b ? null : a; }
    String[] nested(boolean b, boolean c, String[] a) { return b ? a : c ? a : null; }
    String[] nested2(boolean b, boolean c, String[] a) { return b ? (c ? null : a) : a; }
    Supplier<String[]> lam() { return () -> null; }
    Function<String, int[]> lam2() { return s -> { if (s == null) return null; return new int[0]; }; }
    String[] sw(int x) { switch (x) { case 1: return null; default: return new String[0]; } }
    String[] swe(int x) { return switch (x) { case 1 -> null; default -> new String[0]; }; }
    String[] loop(List<String> l) { for (String s : l) { if (s.isEmpty()) return null; } return new String[0]; }
    String[] catchIt() { try { return new String[] { toString() }; } catch (RuntimeException e) { return null; } }
    String[] finallyCatch() { try { return new String[0]; } catch (RuntimeException e) { return null; } finally { System.out.println(); } }
    <X> X[] generic() { return null; }
    static abstract class Base { abstract String[] f(); }
    Base anon() { return new Base() { String[] f() { return null; } }; }
    enum E { A; String[] f() { return null; } }
    interface I { default String[] f() { return null; } static int[] g() { return null; } }
    record R(int a) { String[] f() { return null; } }
    List<String>[] la() { return null; }
    String[] label() { out: { return null; } }
    A() { Runnable r = () -> {}; }
    String[] varargs(String... xs) { return xs.length == 0 ? null : xs; }
    Object[] whileLoop(Iterator<?> it) { while (it.hasNext()) { Object o = it.next(); if (o == null) return null; } return new Object[0]; }
}
