package q;

public class Shapes {
    public static class Pub { int a; public boolean equals(Object o) { return o instanceof Pub && ((Pub) o).a == a; } }
    protected static class Prot { int a; public boolean equals(Object o) { return o instanceof Prot && ((Prot) o).a == a; } }
    static class Pkg { int a; public boolean equals(Object o) { return o instanceof Pkg && ((Pkg) o).a == a; } }
    private static class Priv { int a; public boolean equals(Object o) { return o instanceof Priv && ((Priv) o).a == a; } }
    public abstract static class PubAbs { int a; public boolean equals(Object o) { return o instanceof PubAbs && ((PubAbs) o).a == a; } }
    abstract static class PkgAbs { int a; public boolean equals(Object o) { return o instanceof PkgAbs && ((PkgAbs) o).a == a; } }
    public static class Self { int a; public boolean equals(Self o) { return o.a == a; } }
    public abstract static class SelfAbs { int a; public boolean equals(SelfAbs o) { return o.a == a; } }
    static class SelfPkg { int a; public boolean equals(SelfPkg o) { return o.a == a; } }
    public static class SelfPriv { int a; private boolean equals(SelfPriv o) { return o.a == a; } }
    public static class SelfPkgMethod { int a; boolean equals(SelfPkgMethod o) { return o.a == a; } }
    public static class SelfFalse { int a; public boolean equals(SelfFalse o) { return false; } }
    public static class SelfSame { int a; public boolean equals(SelfSame o) { return o == this; } }
    public static class Other { int a; public boolean equals(String s) { return s.isEmpty(); } }
    public static class Boxed { int a; public boolean equals(Integer o) { return o == a; } }
    public static class Two { int a; public boolean equals(Two x, Two y) { return x == y; } }
    public static class Static { int a; public static boolean equals(Static x) { return x == null; } }
    public static class Both { int a; public boolean equals(Both o) { return o.a == a; } public boolean equals(Object o) { return o instanceof Both && equals((Both) o); } }
    public static class BothSame { int a; public boolean equals(BothSame o) { return o.a == a; } public boolean equals(Object o) { return o == this; } }
    public static class SameBoth { int a; public boolean equals(Object o) { return o == this; } public boolean equals(SameBoth o) { return o.a == a; } }
    public static class Hashed { int a; public boolean equals(Object o) { return o instanceof Hashed && ((Hashed) o).a == a; } public int hashCode() { return a; } }
    public static class SeedHash { int a; public boolean equals(Object o) { return o instanceof SeedHash && ((SeedHash) o).a == a; } public int hashCode(int s) { return s; } }
    public abstract static class AbsHash { int a; public boolean equals(Object o) { return o instanceof AbsHash && ((AbsHash) o).a == a; } public abstract int hashCode(); }
    public abstract static class AbsEquals { public abstract boolean equals(Object o); }
    public static class FromAbsEquals extends AbsEquals { public boolean equals(Object o) { return true; } }
    public static class Iface implements HashIface { int a; public boolean equals(Object o) { return o instanceof Iface && ((Iface) o).a == a; } }
    public interface HashIface { int hashCode(); boolean equals(Object o); }
    public record Rec(int a) { public boolean equals(Object o) { return o instanceof Rec r && r.a == a; } }
    public enum En { ONE { int f() { return 1; } }; int f() { return 0; } }

    class Inner { int b; public boolean equals(Object o) { return o instanceof Inner && ((Inner) o).b == b; } }

    Object anonymous() {
        return new Object() {
            int d;

            public boolean equals(Object o) {
                return o != null && o.hashCode() == d;
            }
        };
    }

    void local() {
        class Local {
            int e;

            public boolean equals(Object o) {
                return o != null && o.hashCode() == e;
            }
        }
        new Local();
    }

    public static class Lines {
        int a;

        @Override
        public boolean equals(Object o) {
            return o instanceof Lines
                && ((Lines) o).a == a;
        }
    }
}
