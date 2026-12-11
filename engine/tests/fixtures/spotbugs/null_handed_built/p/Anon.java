package p;
public class Anon {
    static class Target { Target(String s) { s.length(); } Target(String a, String b) { b.length(); } }
    class In { In(String s) { s.length(); } }
    static class Base { void inst(String s) { s.length(); } }
    static class Leaf extends Base { class Inner { void m() { Leaf.super.inst(null); } } }
    void a() { new Target(null) { }; }
    void b() { new Target("a", null) { void q() {} }; }
    void c() { new In(null) { }; }
    static void d() { new Target(null) { }; }
}
