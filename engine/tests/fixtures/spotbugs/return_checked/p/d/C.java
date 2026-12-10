package p.d;

public class C {
    void a(String s) { try { s.trim(); } catch (RuntimeException e) {
        }
    }
    void b(String s) {
        try {
            s.trim(); } catch (RuntimeException e) { }
    }
    void c(String s) {
        try { s.trim(); } catch (RuntimeException e) { s.length(); }
    }
    void d(String s) {
        try { s.trim(); }
        catch (RuntimeException e) { }
    }
    void e(String s) {
        try { s.trim();
        } catch (RuntimeException e) { }
    }
    void f(String s) {
        try { s.trim(); } finally { s.length(); }
    }
    void g(String s) {
        try { s.trim(); }
        finally { s.length(); }
    }
    void h(String s) {
        synchronized (this) { s.trim(); }
    }
    void i(String s) {
        synchronized (this) {
            s.trim(); }
    }
    void j() {
        try { new IllegalStateException(); }
        catch (RuntimeException e) { }
    }
    void k() {
        try { new IllegalStateException(); } catch (RuntimeException e) { }
    }
    void l(java.math.BigDecimal b) {
        try { b.add(b); }
        catch (RuntimeException e) { }
    }
    void m(String s) {
        try (java.io.StringReader r = new java.io.StringReader(s)) { s.trim(); } catch (Exception e) { }
    }
    void n(String s) throws Exception {
        try (java.io.StringReader r = new java.io.StringReader(s)) { s.trim(); }
    }
    void o(String s) {
        try { s.trim(); } catch (IllegalStateException | IllegalArgumentException e) { }
    }
    void p(String s) {
        try { s.trim(); } catch (IllegalStateException e) { } catch (IllegalArgumentException e) { }
    }
}
