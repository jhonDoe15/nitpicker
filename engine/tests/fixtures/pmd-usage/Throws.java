package a.thrown;

import java.io.*;

class Throws {
    Runnable r = () -> { try { throw new RuntimeException(); } catch (RuntimeException e) { log(e); } };
    void a() {
        try { throw new RuntimeException(); } catch (RuntimeException e) { log(e); }
        try { throw new RuntimeException(); } catch (Exception e) { log(e); }
        try { throw new RuntimeException(); } catch (IllegalStateException e) { log(e); }
        try { throw new RuntimeException(); } catch (RuntimeException e) { throw e; }
        try { throw new RuntimeException(); } catch (RuntimeException e) { throw (e); }
        try { throw new RuntimeException(); } catch (RuntimeException e) { log(e); throw e; }
        try { try { throw new IllegalStateException(); } catch (IllegalStateException e) { throw e; } } catch (RuntimeException e) { log(e); }
        try { try { throw new IllegalStateException(); } catch (IllegalStateException e) { throw e; } catch (RuntimeException e) { log(e); } } catch (RuntimeException e) { log(e); }
        try { try { log(null); } catch (IllegalStateException e) { throw new RuntimeException(e); } } catch (RuntimeException e) { log(e); }
        try { log(null); } catch (IllegalStateException e) { throw new RuntimeException(e); } catch (RuntimeException e) { log(e); }
        try { log(null); } finally { throw new RuntimeException(); }
    }
    void b() throws Exception {
        try { throw new Missing(); } catch (IOException e) { log(e); }
        try { throw new IOException(); } catch (Missing e) { log(e); } catch (IOException e) { log(e); }
        try { throw unknown(); } catch (IOException e) { log(e); }
        try { throw new FileNotFoundException(); } catch (IllegalStateException | IOException e) { log(e); }
        try { throw make(); } catch (IllegalStateException | IOException e) { log(e); }
        try { throw null; } catch (IOException e) { log(e); }
        try { Runnable q = () -> { throw new IllegalStateException(); }; } catch (IllegalStateException e) { log(e); }
        try { new Object() { void f() { throw new IllegalStateException(); } }; } catch (IllegalStateException e) { log(e); }
        try { new Object() { { if (true) throw new IllegalStateException(); } }; } catch (IllegalStateException e) { log(e); }
        try { throw new IllegalStateException(); } catch (Throwable e) { log(e); }
        try { throw new IllegalStateException(); } catch (final Throwable e) { log(e); }
        try { try { log(null); } catch (IllegalStateException | IllegalArgumentException e) { throw e; } } catch (IllegalStateException e) { log(e); } catch (RuntimeException e) { log(e); }
        try { try { log(null); } catch (IllegalStateException | IllegalArgumentException e) { throw e; } } catch (RuntimeException e) { log(e); }
        try (Reader r = open()) { throw new IOException(); } catch (IOException e) { log(e); }
        try { int x = switch (1) { case 1 -> throw new IllegalStateException(); default -> 1; }; } catch (IllegalStateException e) { log(e); }
        try { throw new IllegalStateException(); } catch (Missing | IllegalStateException e) { log(e); }
    }
    <T extends IOException> void c(T t) throws T {
        try { throw t; } catch (IOException e) { log(e); }
        try { throw t; } catch (FileNotFoundException e) { log(e); }
    }
    void npe(NullPointerException p, Throwable x, boolean q) throws Throwable {
        if (q) throw new NullPointerException();
        if (q) throw new NullPointerException("x") { };
        if (q) throw p;
        if (q) throw (NullPointerException) x;
        if (q) throw x;
        if (q) throw null;
        if (q) throw npeOf();
        if (q) throw new SubNpe();
        RuntimeException a = new NullPointerException();
        if (q) throw a;
        RuntimeException b = q ? new NullPointerException() : new IllegalStateException();
        if (q) throw b;
        RuntimeException c = new NullPointerException();
        if (q) c = new IllegalStateException();
        if (q) throw c;
        RuntimeException d = new IllegalStateException();
        d = new NullPointerException();
        if (q) throw d;
        RuntimeException e = new SubNpe();
        if (q) throw e;
        RuntimeException f;
        f = new NullPointerException();
        if (q) throw f;
        RuntimeException g = null;
        if (q) g = new NullPointerException();
        if (q) throw g;
        if (q) throw field;
        if (q) throw this.field;
        if (q) throw fin;
        try { log(null); } catch (NullPointerException z) { throw z; } catch (RuntimeException z) { throw z; }
        RuntimeException h = npeOf();
        throw h;
    }
    RuntimeException field = new NullPointerException();
    final RuntimeException fin = new NullPointerException();
    NullPointerException npeOf() { return null; }
    static class SubNpe extends NullPointerException { }
    IOException make() { return null; }
    Reader open() { return null; }
    void log(Object e) { }
}

class Reassigned {
    void parameter(RuntimeException e) {
        e = new NullPointerException();
        throw e;
    }

    void maybe(RuntimeException e, boolean again) {
        if (again) {
            e = new NullPointerException();
        }
        throw e;
    }

    void given(RuntimeException e) {
        throw e;
    }

    void chosen(int at) {
        RuntimeException e = switch (at) {
            case 1 -> new NullPointerException();
            default -> new NullPointerException();
        };
        throw e;
    }
}
