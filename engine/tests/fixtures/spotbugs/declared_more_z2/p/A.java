package p;
import java.util.*;
import java.util.function.*;
public class A {
    static final Supplier<String[]> S = () -> null;
    final Supplier<int[]> f = () -> null;
    Supplier<Supplier<String[]>> nest() { return () -> () -> null; }
    Supplier<String[]> afterNest() { Runnable r = () -> { Supplier<long[]> q = () -> null; }; return () -> null; }
    static { Supplier<char[]> c = () -> null; }
    { Supplier<double[]> d = () -> null; }
    Function<String, String[]> ref() { return s -> s == null ? new String[0] : null; }
    static class In { Supplier<String[]> s() { return () -> null; } }
    Object anon() { return new Object() { Supplier<String[]> s = () -> null; }; }
    Supplier<String[]> sw(int x) { return switch (x) { case 1 -> () -> null; default -> () -> new String[0]; }; }
}
