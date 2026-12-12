package p;
public class C {
    class Inner { Inner(String s) { s.length(); } }
    static class Nested { Nested(String s) { s.length(); } }
    static class G<T> { class In { In(T t) { t.toString(); } } }
    enum E { A(null), B("x"); E(String s) { s.length(); } }
    record R(String a) { R { a.length(); } }
    record R2(String a, int b) { R2(String a, int b) { this.a = a.trim(); this.b = b; } }
    static int va(String s, Object... rest) { return s.length(); }
    static int vb(String s, String... rest) { return s.length() + rest.length; }
    static class K { K(String s, Object... rest) { s.length(); } }

    Object a1() { return new Inner(null); }
    Object a2(boolean b) { String s = b ? null : "x"; return new Inner(s); }
    Object a3() { return new Nested(null); }
    Object a4() { return new G<String>().new In(null); }
    Object a5() { return new R(null); }
    Object a6(boolean b) { String s = b ? null : "x"; return new R2(s, 1); }
    int a7() { return va(null, 1); }
    int a8() { return va(null); }
    int a9(boolean b) { String s = b ? null : "x"; return vb(s, "a"); }
    Object a10() { return new K(null, 1, 2); }
    int a11() { return va("x", (Object) null); }
    Object a12(boolean b) {
        class Local { Local(String s) { s.length(); } }
        String s = b ? null : "x";
        return new Local(s);
    }
    static Object a13() {
        class Local { Local(String s) { s.length(); } }
        return new Local(null);
    }
    Object a14(String t) {
        class Taking { Taking(String s) { s.length(); t.length(); } }
        return new Taking(null);
    }
}
