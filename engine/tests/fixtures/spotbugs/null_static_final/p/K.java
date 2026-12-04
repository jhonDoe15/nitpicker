package p;
public class K {
    public static final String[] NONE = null;
    public static final String NAME = null;
    static final Object HIDDEN = null;
    private static final int[] PRIV = null;
    public static String[] open = null;
    static String unset;
    public final String inst = null;
    final Object instObj = null;
    int a() { return NONE.length; }
    int b() { return NAME.length(); }
    int c() { return HIDDEN.hashCode(); }
    int d() { return PRIV.length; }
    int e() { return open.length; }
    int f() { return unset.length(); }
    int g() { return inst.length(); }
    int h() { return instObj.hashCode(); }
    int i() { String s = NAME; return s.length(); }
    int j() { int n = NONE.length; n += NAME.length(); return n; }
    static void use(Object o) { o.hashCode(); }
    void k() { use(HIDDEN); }
    int l(K other) { return other.inst.length(); }
    int m() { if (NAME == null) { return 0; } return NAME.length(); }
    int n() { return K.NONE.length; }
}
