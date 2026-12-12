package p;

import java.util.*;

public class U {
    String f;
    U next;
    int n;
    List<Object> list = new ArrayList<>();
    void log(Object o) {}
    void set(String s) { f = s; }
    void setNext(U u) { next = u; }
    static void st(Object o) {}
    int u1(U o) { if (o.f == null) { list.add(o); } return o.f.length(); }
    int u2(U o) { if (o.f == null) { String.valueOf(o); } return o.f.length(); }
    int u3(U o) { if (o.f == null) { Objects.hashCode(o); } return o.f.length(); }
    int u4() { if (f == null) { equals(null); } return f.length(); }
    int u5() { if (f == null) { getClass(); } return f.length(); }
    int u6() throws Exception { if (f == null) { clone(); } return f.length(); }
    int u7() { if (next.f == null) { log(1); } return next.f.length(); }
    int u8() { if (next.f == null) { next.log(1); } return next.f.length(); }
    int u9(U o) { if (o.f == null) { o.toString(); } return o.f.length(); }
    int u10(U o) { if (o.f == null) { o.hashCode(); } return o.f.length(); }
    int u11(U o) { if (o.f == null) { st(o.next); } return o.f.length(); }
    int u12(U o) { if (o.next.f == null) { st(o); } return o.next.f.length(); }
    int u13(U o) { if (o.f == null) { list.add(this); } return o.f.length(); }
    int u14() { if (f == null) { list.add(this); } return f.length(); }
    int u15() { if (f == null) { String.valueOf(this); } return f.length(); }
    int u16(U o) { if (o.f == null) { o.log(o); } return o.f.length(); }
    int u17(U o) { if (o.f == null) { o.equals(null); } return o.f.length(); }
}
