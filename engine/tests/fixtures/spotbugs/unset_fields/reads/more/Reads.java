package reads.more;
import java.util.*;
class A1 {
    List<String> n1;
    Map<String,Object> n2 = null;
    int r() {
        n2.put("a", n1.get(0));
        return n1.size();
    }
    void q() {
        for (int i = 0; i < n1.size(); i++) n2.get(n1.get(i));
    }
    boolean z(String o) {
        return o.equals(n1) || n1 != null && n1.isEmpty();
    }
    boolean z2() {
        return Objects.isNull(n1) || n1.isEmpty();
    }
    boolean z3() {
        if (n2 == null || n1.isEmpty()) return n1 == null;
        return n2.isEmpty();
    }
    int z4() {
        try {
            q();
        }
        finally {
            n1.clear();
        }
        return 1;
    }
}
class A2 {
    A2 next;
    String s;
    int depth() {
        int d = 0;
        for (A2 a = next; a != null; a = a.next) d++;
        return d;
    }
    int q() {
        A2 a = this;
        while (a.next != null) a = a.next;
        return a.s.length();
    }
    int q2() {
        return next.next.s.length();
    }
    int q3() {
        return this.s.length() + next.hashCode();
    }
}
class A3 {
    String n1;
    int r(Object o) {
        if (o != null) {
            return n1.length();
        }
        return 0;
    }
    int r2(Object o) {
        String x = n1;
        return o == null ? x.length() : 1;
    }
    int r3(Object o) {
        String x = n1;
        return x == null ? 1 : n1.length();
    }
    int r4() {
        String x;
        if ((x = n1) == null) return 1;
        return n1.length() + x.length();
    }
    void r5() {
        while (n1 == null) {
        }
        n1.trim();
    }
    void r6() {
        do {
            n1.trim();
        }
        while (n1 != null);
    }
    void r7(int i) {
        if (i > 1) {
            if (n1 == null) return;
        }
        n1.trim();
    }
}
class A4 {
    static String n1;
    static Object n2 = null;
    int r() {
        return n1.length() + n2.hashCode();
    }
    volatile String n3;
    int r3() {
        return n3.length();
    }
    final String n4 = null;
    int r4() {
        return n4.length();
    }
    int r5(A4 a) {
        a.n4.length();
        return a.hashCode();
    }
}
class P {
    protected String n1;
}
class A5 extends P {
    int r() {
        return n1.length();
    }
    int r2() {
        return this.n1.length() + super.n1.length();
    }
    class I {
        int r3() {
            return n1.length();
        }
    }
}
class A6 {
    Object[] n1;
    Object[][] n2;
    int r() {
        n1[0] = "a";
        return 1;
    }
    int r2() {
        return n2[0].length;
    }
    Object r3() {
        return n1.clone();
    }
    Object r4() {
        return n1.length;
    }
    void r5() {
        n2[0][1] = n1[2];
    }
}
class B {
    Integer c;
    void r() {
        int x = c;
    }
    boolean r2() {
        return c == 1;
    }
    boolean r3() {
        return c.equals(1);
    }
    Object r4(boolean b) {
        return b ? c : 1;
    }
}
class C {
    Object o;
    void r() {
        try (java.io.StringReader x = (java.io.StringReader) o) {
            x.read();
        }
        catch (Exception e) {
        }
    }
    int r2() {
        return ((String) o).length();
    }
    String r3() {
        return (String) o;
    }
}
class A7 {
    String n1;
    abstract static class B {
        int r(A7 a) {
            return a.n1.length();
        }
    }
    A7() {
        n1.trim();
    }
}
class Al {
    String x1;
}
class Bl {
    String r(Al a) {
        return a.x1;
    }
}
class Cl {
    String x2;
    Cl(Cl c) {
        x2 = c.x2;
    }
}
class Dl {
    String x3;
    Dl(Dl c) {
        this.x3 = c.x3;
    }
    Object z() {
        return x3;
    }
}
class El {
    String x4;
    void w() {
        x4 = x4 + "a";
    }
}
class Fl {
    int n;
    Fl f;
    void w() {
        n += 1;
        f.n++;
    }
    int z() {
        return f.n;
    }
}
class Am {
    String x1;
    {
        x1 = null;
    }
    String x2 = x1;
    Am() {
        System.out.println(x1);
    }
    Am(int i) {
    }
    class I {
        Object z() {
            return x1;
        }
    }
    Object z() {
        return x2;
    }
}
class Jm {
    Object z(Am a) {
        return a.x1;
    }
}
