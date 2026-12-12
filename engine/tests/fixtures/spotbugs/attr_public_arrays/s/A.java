package s;
public class A {
    public Object[] storeThenWrite;
    public Object[] writeThenStore;
    public static String[] clinitWritten = new String[1];
    static { clinitWritten[0] = "c"; }
    public String[] initializeWritten = new String[1];
    public String[] compound = new String[1];
    public String[] otherInstance = new String[1];
    public String[] ternary1 = new String[1];
    public String[] ternary2 = new String[1];
    public String[] viaGetter = new String[1];
    public String[] cloned = new String[1];
    public String[] nulled = new String[1];
    public char[] chars = new char[1];
    public Runnable[] tasks = new Runnable[1];
    public String[] loopWritten = new String[3];
    public String[] suppressed = new String[1];
    public String[] arg = new String[1];
    public static String[] staticOther = new String[1];
    void a(Object[] o) { storeThenWrite = o; storeThenWrite[0] = "q"; }
    void b(Object[] o) { writeThenStore[0] = "q"; writeThenStore = o; }
    void initialize() { initializeWritten[0] = "i"; }
    void c() { compound[0] += "x"; }
    void d(A other) { other.otherInstance[0] = "o"; }
    void e(boolean f) { (f ? ternary1 : ternary2)[0] = "t"; }
    String[] getViaGetter() { return viaGetter; }
    void f() { getViaGetter()[0] = "g"; }
    String[] g() { String[] c = cloned.clone(); c[0] = "x"; return c; }
    void h() { nulled[0] = null; }
    void i() { chars[0] = 'c'; tasks[0] = () -> {}; }
    void j() { for (int k = 0; k < loopWritten.length; k++) loopWritten[k] = "l" + k; }
    @edu.umd.cs.findbugs.annotations.SuppressFBWarnings("PA_PUBLIC_ARRAY_ATTRIBUTE")
    void k() { suppressed[0] = "s"; }
    void l() { java.util.Arrays.asList(arg).set(0, "z"); }
    static void m(A a) { staticOther[0] = "so"; }
}
