package p;
import java.util.concurrent.atomic.*;
class A { org.slf4j.Logger l; Object s;
static class K { protected final A z; private final AtomicBoolean b = new AtomicBoolean(false); K(A z, Object o) { this.z = z; } public String toString() { return "K " + z + ", b=" + b.get() + "]"; } }
static class K1 { protected final A z; K1(A z) { this.z = z; } public String toString() { return "K " + z; } }
static class K2 { private final AtomicBoolean b = new AtomicBoolean(false); public String toString() { return "K " + b.get(); } }
static class N { final Object z; N(Object z) { this.z = z; } }
class O extends A { void stop() {
 K d = new K(A.this, this); l.info("{}", d.toString());
 K1 e = new K1(A.this);
 l.info("{}", e.toString()); } }
void a(final A x) { new A() { void stop() {
 K d = new K(x, this);
 l.info("{}", d.toString());
 K1 e = new K1(x);
 l.info("{}", e.toString()); } }; }
void b(final A x) {
 K d = new K(x, this);
 l.info("{}", d.toString());
 K1 e = new K1(x);
 l.info("{}", e.toString()); 
 l.info("{}", new K2().toString()); 
 }
void c() { l.info("{}", new N(s).toString()); }
void d(N n) { l.info("{}", n.toString()); }
void e(N n) { l.info("{}", s.toString()); }
void f(N n) { l.info("{}", new Object().toString()); }
void g(N n) { l.info("{}", new java.util.ArrayList<String>().toString()); }
void h(N n) { l.info("{}", new Thread().toString()); }
void i(N n) { l.info("{}", this.toString()); }
void j(N n) { l.info("{}", super.toString()); }
void k(N n) { l.info("{}", toString()); }
}
