package p.h;

public class V {
    String f;

    public boolean pub(String p) {
        return p == f;
    }

    protected boolean prot(String p) {
        return p == f;
    }

    private boolean priv(String p) {
        return p == f;
    }

    boolean pkg(String p) {
        return p == f;
    }

    public static boolean pubStatic(String p, String q) {
        return p == q;
    }

    public boolean pubFieldOnly() {
        return f == f.trim();
    }

    public boolean pubLocal(String p) {
        String a = p;
        return a == f;
    }

    public boolean pubMerged(boolean c, String p, String q) {
        String a = c ? p : q;
        return a == f;
    }

    public V(String p) {
        boolean b = p == f;
    }

    public Object lambda() {
        return (java.util.function.Predicate<String>) s -> s == f;
    }

    public Object anon() {
        return new Object() {
            public boolean x(String q) {
                return q == f;
            }
        };
    }

    static class Nested {
        public boolean x(String q) {
            return q == "a";
        }
    }

    private static class PrivNested {
        public boolean x(String q) {
            return q == "a";
        }
    }

    public boolean pubStatics(V v) {
        return v.f == f;
    }
}

class PkgClass {
    public boolean x(String q) {
        return q == "a";
    }
}

interface I {
    default boolean x(String q) {
        return q == "a";
    }
}
