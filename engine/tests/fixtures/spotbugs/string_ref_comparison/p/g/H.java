package p.g;

public class H {
    String f;
    final String ff;
    final String fi = new String("a");
    final String fc = "c";
    static final String SN = new String("s");
    static String plain;
    Object of;

    H(String p) {
        ff = p;
    }

    boolean finalField() {
        return ff == f;
    }

    boolean finalInit() {
        return fi == f;
    }

    boolean finalConst() {
        return fc == f;
    }

    boolean staticNonConst() {
        return SN == f;
    }

    boolean blockedDyn(boolean c, String p) {
        String a = c ? p : f;
        return a == p.trim();
    }

    boolean blockedParam(boolean c, String p, String q) {
        String a = c ? p : f;
        return a == q;
    }

    boolean blockedLit(boolean c, String p) {
        String a = c ? p : f;
        return a == "x";
    }

    boolean blockedObj(boolean c, String p, Object o) {
        String a = c ? p : f;
        return a == o;
    }

    Object anon(String p) {
        return new Object() {
            boolean x(String q) {
                return p == q;
            }
            boolean y() {
                return p == plain;
            }
            boolean z() {
                return ff == plain;
            }
        };
    }

    class Inner {
        boolean x() {
            return ff == plain;
        }
        boolean y() {
            return f == plain;
        }
    }

    record R(String a, String b) {
        boolean same() {
            return a == b;
        }
        boolean viaAccessor() {
            return a() == b();
        }
    }

    boolean finalOther(H h) {
        return h.ff == f;
    }

    boolean finalVsLit() {
        return ff == "x";
    }

    boolean finalVsFinal(H h) {
        return ff == h.fi;
    }

    boolean dynVsLit(String p) {
        return p.trim() == "x";
    }

    boolean paramVsNullMerge(boolean c, String p) {
        String a = c ? p : null;
        return a == p;
    }

    boolean localStaticAssigned(String p) {
        String a = "x";
        return a == p;
    }
}
