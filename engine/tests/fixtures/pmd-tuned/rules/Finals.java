package p;

import java.io.InputStream;
import java.util.List;

public class Finals {
    Finals(int a, final int b, int unused) { System.out.println(a + b); }

    int m(int a, int b, int c, int... d) {
        a = 1;
        b++;
        int x = 1;
        int y;
        int z;
        if (c > 1) { y = 1; } else { y = 2; }
        z = 1;
        z = 2;
        int never = 3;
        final int f = 1;
        int p = 1, q = 2;
        int p2 = 1, q2 = 2;
        q2++;
        int late;
        while (c > d.length) { late = 1; System.out.println(late); }
        int cond;
        if (c > 2) { cond = 1; }
        cond = 2;
        int tried;
        try { tried = 1; System.out.println(); } catch (RuntimeException e) { tried = 2; }
        int lam = 1;
        Runnable r = () -> System.out.println(lam);
        int arr[] = {1};
        arr[0] = 2;
        for (int i = 0; i < 1; i++) { int inner = i; System.out.println(inner); }
        for (String s : List.of("")) { System.out.println(s); }
        for (String s : List.of("")) { s = "a"; System.out.println(s); }
        for (final String s : List.of("")) { System.out.println(s); }
        try (InputStream in = null) { System.out.println(in); } catch (Exception e) { }
        int blank;
        blank = 1;
        Object o = new Object() { int k = x; void t(int u) { System.out.println(u); } };
        int self = 1;
        self += 1;
        int sw;
        switch (c) { case 1: sw = 1; break; default: sw = 2; }
        return x + y + z + f + p + q + p2 + q2 + cond + tried + blank + self + sw + arr.length;
    }

    abstract static class A { abstract void q(int a); native void n(int b); }
    interface I { default int d(int a) { return a; } }
    record R(int a) { R { a = a + 1; } R(String s) { this(s.length()); } }
    void lambda(java.util.function.Function<Integer, Integer> f) { f = (Integer i) -> i; }
    void val() { lombok.val v = 1; lombok.var w = 2; System.out.println(v + w); }
}
