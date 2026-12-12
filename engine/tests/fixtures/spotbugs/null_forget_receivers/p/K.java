package p;

import java.util.*;

public class K {
    String f;
    String g;
    static String sf;
    Runnable r;
    StringBuilder sb = new StringBuilder();
    List<String> list = new ArrayList<>();
    void log(Object o) {}
    void set(String s) { f = s; }
    void setG(String s) { g = s; }
    void viaSet() { set("x"); }
    final void fin() {}
    private void priv() {}
    static void st() {}
    static void sw(K k) { k.f = "a"; }
    static void ssf() { sf = "a"; }
    int k1(K o) { if (f == null) { o.log(1); } return f.length(); }
    int k2(K o) { if (f == null) { o.set("a"); } return f.length(); }
    int k3(K o) { if (f == null) { o.setG("a"); } return f.length(); }
    int k4(K o) { if (f == null) { o.fin(); } return f.length(); }
    int k5(K o) { if (f == null) { o.viaSet(); } return f.length(); }
    int k6() { if (f == null) { fin(); } return f.length(); }
    int k7() { if (f == null) { setG("a"); } return f.length(); }
    int k8() { if (f == null) { sw(new K()); } return f.length(); }
    int k9(Other x) { if (f == null) { x.mutate(this); } return f.length(); }
    int k10() { if (f == null) { r.run(); } return f.length(); }
    int k11() { if (f == null) { sb.append("x"); } return f.length(); }
    int k12() { if (f == null) { list.add("x"); } return f.length(); }
    int k14() { if (f == null) { priv(); } return f.length(); }
    int k15() { if (f == null) { System.out.println(); } return f.length(); }
    int k16() { if (f == null) { st(); } return f.length(); }
    int k17(K o) { if (f == null) { o.priv(); } return f.length(); }
    int k18(K o) { if (f == null) { o.toString(); } return f.length(); }
    int k19() { if (sf == null) { log(1); } return sf.length(); }
    int k20() { if (sf == null) { st(); } return sf.length(); }
    int k21() { if (sf == null) { System.out.println(); } return sf.length(); }
    int k22(K o) { if (sf == null) { o.log(1); } return sf.length(); }
    int k23(Other x) { if (f == null) { x.noop(); } return f.length(); }
    int k24(Other x) { if (f == null) { x.mutate(new K()); } return f.length(); }
    int k25() { if (f == null) { toString(); } return f.length(); }
    int k26() { if (f == null) { hashCode(); } return f.length(); }
    int k27(K o) { if (o.f == null) { log(1); } return o.f.length(); }
    int k28(K o) { if (o.f == null) { o.log(1); } return o.f.length(); }
    int k29(K o) { if (o.f == null) { o.set("a"); } return o.f.length(); }
    int k30(K o) { if (o.f == null) { set("a"); } return o.f.length(); }
}
class Other {
    void mutate(K k) { k.f = "b"; }
    void noop() {}
}
