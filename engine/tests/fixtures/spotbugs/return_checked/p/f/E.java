package p.f;

public class E {
    void a(String s) {
        synchronized (this) { s.trim();
        }
    }
    void b(String s) {
        try { s.trim(); } catch (RuntimeException e) {
            s.length();
        }
    }
    void c(String s) {
        try { s.trim(); } finally {
            s.length();
        }
    }
    void d(String s) {
        try {
            s.length();
        } catch (RuntimeException e) { s.trim(); } finally {
            s.length();
        }
    }
    void e(String s) {
        try {
            s.length();
        } catch (RuntimeException e) { s.trim(); } finally { s.length(); }
    }
    void f(String s) {
        try { s.trim(); throw new IllegalStateException(); } catch (RuntimeException e) {
        }
    }
    void g(String s) {
        try { s.trim(); } catch (IllegalStateException e) {
        } catch (RuntimeException e) {
        }
    }
    void h() {
        try { new IllegalStateException(); } catch (RuntimeException e) {
        }
    }
}
