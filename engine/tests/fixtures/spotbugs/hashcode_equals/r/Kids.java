package r;

/**
 * Doc.
 */
@Deprecated
public class Kids extends Base {
    int b = 3;

    public int get() {
        return b;
    }

    public Kids() {
        b = 4;
    }

    public static class Plain extends Base { }
    static class Pkg extends Base { }
    public final static class Fin extends Base { int c; }
    public abstract static class Abs extends Base { }
    public static class BelowAbs extends Abs { }
    public static class Concrete extends Base { public boolean equals(Concrete o) { return true; } }
    public static class Hashed extends Base { public int hashCode() { return 1; } }
    public static class Mid extends Base { }
    public static class BelowMid extends Mid { }
    public abstract static class Same { public boolean equals(Object o) { return o == this; } }
    public static class BelowSame extends Same { }
    public abstract static class Never { public boolean equals(Object o) { return false; } }
    public static class BelowNever extends Never { }
    public static class Open { public boolean equals(Object o) { return o == null; } }
    public static class BelowOpen extends Open { }

    Object anonymous() {
        return new Base()
        {
            int c = 5;
        };
    }

    Object spread(int y) {
        return
            new
                Base() {
                };
    }

    static Base field = new Base() { };
}
