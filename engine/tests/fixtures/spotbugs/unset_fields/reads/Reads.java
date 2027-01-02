package reads;
import java.util.*;
class A1 {
    String n1;
    int r(A1 a) {
        return a.n1.length();
    }
    int r2(A1 a) {
        if (a.n1 != null) return 1;
        return a.n1.length();
    }
    int r3() {
        int k = 0;
        for (;;) {
            k += n1.length();
            if (n1 == null) return k;
        }
    }
    int r4() {
        boolean b = n1 != null;
        if (b) return n1.length();
        return 0;
    }
}
class A2 {
    String n1;
    int r(boolean b) {
        if (b) return n1.length();
        return n1.hashCode();
    }
    String r2() {
        return n1.toString() + n1.trim();
    }
    void r3() {
        Objects.requireNonNull(n1).trim();
    }
    Object r4() {
        return n1.trim().trim();
    }
}
class A3 {
    String n1;
    int r() {
        String s = n1;
        s = s.trim();
        return s.length();
    }
    int r2() {
        String s = n1;
        if (s != null) return s.length();
        return 0;
    }
    int r3() {
        String s = n1;
        if (n1 != null) return s.length();
        return 0;
    }
    int r4(String o) {
        String s = o != null ? o : n1;
        return s.length();
    }
}
class A4 {
    String n1;
    int r() {
        try {
            return n1.length();
        }
        catch (NullPointerException e) {
            return 0;
        }
    }
    int r2() {
        n1 = n1;
        return n1.length();
    }
}
class B4 {
    int[] a1;
    Object[] a2;
    int r() {
        return a1[0];
    }
    void w() {
        a1[0] = 1;
    }
    Object q() {
        return a2[1];
    }
    void q2() {
        a2[1] = null;
    }
    int l() {
        for (Object o : a2) return 1;
        return 0;
    }
}
class A5 {
    RuntimeException e1;
    void r() {
        throw e1;
    }
    Integer i1;
    int q() {
        return i1 + 1;
    }
    Boolean b1;
    int z() {
        if (b1) return 1;
        return 0;
    }
    Object lo;
    void sy() {
        synchronized (lo) {
            System.out.println();
        }
    }
}
enum E {
    P, Q }
class A6 {
    E e1;
    int r() {
        switch (e1) {
            case P: return 1;
            default: return 2;
        }
    }
    String s1;
    int r2() {
        switch (s1) {
            case "a": return 1;
            default: return 2;
        }
    }
    String s2;
    int r3() {
        return switch (s2) {
            case "a" -> 1;
            default -> 2;
        };
    }
}
class A7 {
    static class N {
        String x1;
    }
    N n1;
    int r() {
        return n1.x1.length();
    }
    int r2() {
        n1.x1 = "a";
        return 1;
    }
}
interface G {
    void go();
}
class A8 {
    G g1;
    Runnable r() {
        return g1::go;
    }
    Runnable r2() {
        return () -> g1.go();
    }
    void r3() {
        g1.go();
        g1.go();
        g1.go();
    }
}
class H {
    String h1;
    String r() {
        return "a" + h1 + h1.length();
    }
    boolean e() {
        return h1.equals("a");
    }
    boolean e2() {
        return "a".equals(h1);
    }
}
class A9 {
    String n1;
    int r() {
        assert n1 != null;
        return n1.length();
    }
}
abstract class Aa {
    String n1;
    int r() {
        return n1.length();
    }
}
abstract class Ab {
    protected String n2;
    int r() {
        return n2.length();
    }
}
class Ac {
    protected String n3;
}
class Ad extends Ac {
    int r() {
        return n3.length();
    }
}
class Ae {
    private Object n1;
    int r() {
        return ((String) n1).length();
    }
    boolean r2() {
        return n1 instanceof String s && s.length() > 1;
    }
    boolean r3() {
        return n1 instanceof String;
    }
    int r4() {
        if (n1 instanceof String) return n1.hashCode();
        return 0;
    }
    int r5() {
        if (r3()) return n1.hashCode();
        return 0;
    }
}
