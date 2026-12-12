package p;
public class W {
    boolean a(String password) {
        boolean x = password.equals("a");
        boolean y = password.equals("b");
        return x && y;
    }
    boolean b(String password, boolean f) { return password.equals(f ? "a" : "b"); }
    boolean c(String password, boolean f) { return password.equals(f ? "a" : "a"); }
    boolean d(String password) { return password.equals("x".trim()); }
    boolean e(String password) { return password.equals("x".toUpperCase()); }
    boolean f(String password) { String p = password; return p.equals("x"); }
    boolean g(String password) { String other = password; return other.equals("x"); }
    boolean h(String pwd) { return pwd.equals(String.valueOf("x")); }
    boolean i(String password) { return password.equals(new String("x")); }
    boolean j(String password) { return password.concat("y").equals("x"); }
    boolean k(String password) { return password.equals("x" + 1); }
    boolean l(String password) { return password.equals("x") ? true : password.equals("y"); }
    boolean m(String password) { return password.isEmpty() || password.equals("null"); }
    boolean n(String password) { return "".equals(password); }
    boolean o(String password) { return password.equals(" "); }
    boolean q(CharSequence password) { return password.equals("x"); }
    boolean r(String hashedPwd) { return hashedPwd.equals("x"); }
    boolean s(String password) { return password.substring(1).equals("x"); }
    boolean t(String pass) { String password = pass; return password.equals("x"); }
    boolean u(String password) { return password.equals(W.class.getName()); }
    static boolean v(String password) { return password.equals("x"); }
    W(String password) { boolean z = password.equals("ctor"); }
    boolean w(String password) { return password.hashCode() == "x".hashCode(); }
}
