package q;

public class Below {
    public static class Field extends Hashing { int y; public boolean equals(Object o) { return o instanceof Field && ((Field) o).y == y; } }
    static class PkgField extends Hashing { int y; public boolean equals(Object o) { return o instanceof PkgField && ((PkgField) o).y == y; } }
    private static class PrivField extends Hashing { int y; public boolean equals(Object o) { return o instanceof PrivField && ((PrivField) o).y == y; } }
    public static class NoField extends Hashing { public boolean equals(Object o) { return o instanceof NoField && o.hashCode() == 1; } }
    public static class StaticField extends Hashing { static int s; public boolean equals(Object o) { return o instanceof StaticField; } }
    public static class TransientField extends Hashing { transient int t; public boolean equals(Object o) { return o instanceof TransientField && ((TransientField) o).t == t; } }
    public static class FinalField extends Hashing { final int c = 1; public boolean equals(Object o) { return o instanceof FinalField && ((FinalField) o).c == c; } }
    public static class ConstantField extends Hashing { static final int C = 1; public boolean equals(Object o) { return o instanceof ConstantField && o.hashCode() == C; } }
    public abstract static class Abs extends Hashing { int y; public boolean equals(Object o) { return o instanceof Abs && ((Abs) o).y == y; } }
    public static class SelfOnly extends Hashing { int y; public boolean equals(SelfOnly o) { return o.y == y; } }
    public static class Same extends Hashing { int y; public boolean equals(Object o) { return o == this; } }
    public static class False extends Hashing { int y; public boolean equals(Object o) { return false; } }
    public static class TypeOnly extends Hashing { int y; public boolean equals(Object o) { return o instanceof Hashing; } }
    public static class TypeTest extends Hashing { int y; public boolean equals(Object o) { if (o instanceof Hashing) { return true; } return false; } }
    public static class Throws extends Hashing { int y; public boolean equals(Object o) { throw new IllegalStateException(); } }
    public static class True extends Hashing { int y; public boolean equals(Object o) { return true; } }
    public static class Super extends Hashing { int y; public boolean equals(Object o) { return super.equals(o); } }
    public static class Middle extends Hashing { }
    public static class Deeper extends Middle { int y; public boolean equals(Object o) { return o instanceof Deeper && ((Deeper) o).y == y; } }
    public static class FinalHash { public final int hashCode() { return 1; } }
    public static class BelowFinal extends FinalHash { int y; public boolean equals(Object o) { return o instanceof BelowFinal && ((BelowFinal) o).y == y; } }

    Object anonymous() {
        return new Hashing() {
            int z;

            public boolean equals(Object o) {
                return o != null && o.hashCode() == z;
            }
        };
    }

    Object bare() {
        return new Hashing() {
            public boolean equals(Object o) {
                return o != null && o.hashCode() == 2;
            }
        };
    }
}
