package p;

public class K {
    String f;
    String g = "x";
    private String h;
    static String sf;
    K(String a) { f = a; }
    void log(Object o) {}
    int c1() { if (f != null) { log(1); } return f.length(); }
    int c2() { if (g != null) { log(1); } return g.length(); }
    int c3() { if (h != null) { log(1); } return h.length(); }
    int c4() { if (sf != null) { log(1); } return sf.length(); }
    int c5() { if (f == null) { log(1); } return f.length(); }
    int c6(K o) { if (o.f != null) { log(1); } return o.f.length(); }
    int c7() { if (f != null) { log(1); } return f.length(); }
}
