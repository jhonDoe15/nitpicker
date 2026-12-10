package p.e;

public class D {
    D a(D d) { try { d.pure(); } catch (RuntimeException e) { } return d; }
    D b(D d) {
        try { d.pure(); }
        catch (RuntimeException e) { }
        return d;
    }
    D pure() { return this; }
    void c(java.io.File f) {
        try { f.delete(); }
        catch (RuntimeException e) { }
    }
    void twr(String s) throws Exception {
        try (java.io.StringReader r = new java.io.StringReader(s)) { s.trim();
        }
    }
    void twr2(String s) throws Exception {
        try (java.io.StringReader r = new java.io.StringReader(s)) {
            s.trim(); }
    }
    void fin(String s) {
        try { s.trim(); } catch (RuntimeException e) { } finally {
            s.length(); }
    }
    void fin2(String s) {
        try { s.trim(); } catch (RuntimeException e) {
        } finally { s.length(); }
    }
    void ret(String s) {
        try { s.trim(); return; } catch (RuntimeException e) { }
    }
}
