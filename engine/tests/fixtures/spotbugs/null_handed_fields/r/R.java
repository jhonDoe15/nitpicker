package r;
import p.D;
public class R {
    D d = new D();
    String mine;
    void a() { if (d.f == null) { d.inst(d.f); } }
    void b() { if (D.sf == null) { D.stat(D.sf); } }
    void c() { if (d.f == null) { new D(d.f); } }
    void e() { if (d.f == null) { System.out.println(); } d.inst(d.f); }
    void g() { if (mine == null) { D.stat(mine); } }
}
