package p;
public class S extends D {
    String own;
    String never;
    String built;
    String written;
    S other;
    S() { built = "b"; }
    void set() { written = "w"; }
    void mine(String s) { s.length(); }
    void a1() { f = null; inst(f); }
    void a2() { own = null; inst(own); }
    void a3() { own = null; mine(own); }
    void a4() { if (f == null) { inst(f); } }
    void a5() { if (pf == null) { inst(pf); } }
    void a6() { if (never == null) { inst(never); } }
    void a7() { if (built == null) { inst(built); } }
    void a8() { if (written == null) { inst(written); } }
    void a9() { if (other.own == null) { inst(other.own); } }
    void a10() { own = null; stat(own); }
    void a11() { if (f == null) { System.out.println(); } inst(f); }
    void a12() { if (sf == null) { inst(sf); } }
    class In {
        String q;
        void x() { if (q == null) { inst(q); } }
        void y() { if (own == null) { inst(own); } }
    }
}
