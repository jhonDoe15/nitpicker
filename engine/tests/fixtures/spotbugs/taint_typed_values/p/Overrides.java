package p;
import java.util.*;
class D { org.slf4j.Logger l; String s;
static class Kid extends ArrayList<String> { public String get(int i) { return "a"; } }
static class Kid2 extends ArrayList<String> { String f; public String get(int i) { return f; } }
static class Kid3 extends ArrayList<String> { String f; public boolean add(String i) { f = i; return true; } }
static class M1 extends HashMap<String, String> { public String get(Object i) { return "a"; } }
static class P1 extends Properties { public String getProperty(String i) { return "a"; } }
static class D1 extends Date { String f; public String toString() { return f; } }
static class S1 implements Supp { public String toString() { return "a"; } }
interface Supp { }
static abstract class Ab { public abstract String toString(); }
void a(Kid p) { l.info("{}", p.get(0)); }
void b(Kid2 p) { l.info("{}", p.get(0)); }
void c() { l.info("{}", new Kid2().get(0)); }
void d() { Kid3 k = new Kid3(); k.add(s); l.info("{}", k); }
void e(M1 p) { l.info("{}", p.get("a")); }
void f(P1 p) { l.info("{}", p.getProperty("a")); }
void g() { l.info("{}", new D1().toString()); }
void h(S1 p) { l.info("{}", p.toString()); }
void i(Supp p) { l.info("{}", p.toString()); }
void j(Ab p) { l.info("{}", p.toString()); }
void n(S1 p) { Object o = p; l.info("{}", o.toString()); }
void o() { Kid3 k = new Kid3(); k.add("a"); l.info("{}", k.get(0)); }
void q() { Kid3 k = new Kid3(); k.add(s); l.info("{}", k.get(0)); }
}
