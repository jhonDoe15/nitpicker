import java.util.*;
public final class Confused {
    protected int field;
    protected static int stat;
    protected final int fin = 3;
    protected static final int CONST = 3;
    protected static final Object OBJ = new Object();
    protected void method() {}
    protected static void sm() {}
    private int priv;
    int pack;
    protected String text, other;
    protected volatile int v;
    protected transient int t;
    protected Confused() {}
    static final class In { protected int a; }
    private static final class Hid { protected int a; }
    static class NotFinal { protected int a; }
    enum E { A; protected int a; }
    enum Body { A { protected int z; }; protected int a; }
    record R(int x) { protected static int a; }
    Object anon = new Object() { protected int a; };
    void m() { final class L { protected int a; } new L(); }
    static final class Sub extends NotFinal { protected int a; protected int b; }
    @SuppressWarnings("x")
    protected int annotated;
}
final class Second {
    protected int a;
}
sealed interface Shape permits Circle {}
final class Circle implements Shape { protected int r; }
