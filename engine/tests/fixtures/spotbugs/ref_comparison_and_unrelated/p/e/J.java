package p.e;

public class J {
    final String ff = new String("a");
    String f;

    boolean paramFinal(String p) {
        return p == ff;
    }

    boolean finalParam(String p) {
        return ff == p;
    }

    boolean unrelatedP2(Object o, Object q) {
        return (I1) o == (C1) q;
    }

    boolean localDyn(String p) {
        String a = p.trim();
        String b = a;
        return f == b;
    }

    boolean rcLocals(Integer x) {
        Integer y = 5;
        return y == x;
    }

    boolean rcFieldCall() {
        return Integer.valueOf(7) == Integer.valueOf(7);
    }
}
