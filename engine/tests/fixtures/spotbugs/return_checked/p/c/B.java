package p.c;

import java.io.File;

public class B {
    int lostInt(String s) { s.compareTo("x"); return 0; }
    boolean lostBool(String s) { s.isEmpty(); return true; }
    String lostStr(String s) { s.intern(); return s; }
    Object lostObj(String s) { s.intern(); return s; }
    int notLost(String s) { s.intern(); return 0; }
    File lostP3(File f) { f.getAbsoluteFile(); return f; }
    Object lostP3Obj(File f) { f.getParentFile(); return f; }
    String ownLost(Own o) { o.jsr(); return ""; }
    Integer ownLostSame(Own o) { o.boxed(); return 1; }
    void own2(Imm2 i) { i.withX(1); }
    void own3(Imm3 i) { i.next(); }
    void own4(Imm4 i) { i.with(1); }
    void synchronizedBlock(String s) { synchronized (this) { s.trim(); } }
    void finallyBlock(String s) { try { s.trim(); } finally { s.length(); } }
    void finallyEmpty(String s) { try { s.trim(); } finally { } }
    void tryMulti(String s) {
        try { s.trim(); }
        catch (RuntimeException e) { }
    }
    void tryTwo(String s) {
        try { s.trim(); s.trim(); } catch (RuntimeException e) { }
    }
    void exc2(String s) {
        try {
            new IllegalStateException();
        } catch (RuntimeException e) {
        }
    }
}

class Own {
    @javax.annotation.CheckReturnValue String jsr() { return ""; }
    @javax.annotation.CheckReturnValue Integer boxed() { return 1; }
}

final class Imm2 {
    static int count;
    final int x;
    Imm2(int x) { this.x = x; }
    Imm2 withX(int y) { count++; return new Imm2(y); }
}

class Imm3 {
    int x;
    Imm3 next() { x++; return new Imm3(); }
}

final class Imm4 {
    private final int[] xs = new int[1];
    Imm4 with(int y) { xs[0] = y; return new Imm4(); }
}
