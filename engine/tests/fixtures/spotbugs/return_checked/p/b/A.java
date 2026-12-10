package p.b;

import java.math.BigDecimal;

public class A {
    void jsr(Own o) { o.jsr(); }
    void ep(Own o) { o.ep(); }
    void sb(Own o) { o.sb(); }
    void sbLow(Own o) { o.sbLow(); }
    void sbHigh(Own o) { o.sbHigh(); }
    void classLevel(Marked m) { m.value(); }
    void classLevelIgnore(Marked m) { m.ignored(); }
    void classLevelVoid(Marked m) { m.none(); }
    void classCtor() { new Marked(); }
    void pkg(p.b.q.InPkg i) { i.value(); }
    void pkgCtor() { new p.b.q.InPkg(); }
    void pkgStatic() { p.b.q.InPkg.make(); }
    void interfaceMarked(Api a) { a.call(); }
    void overridden(Sub s) { s.jsr(); }
    void tryCatch(Own o) { try { o.jsr(); } catch (RuntimeException e) { } }
    void tryCatchTrim(String s) { try { s.trim(); } catch (RuntimeException e) { } }
    void tryCatchCtor() { try { new IllegalStateException(); } catch (RuntimeException e) { } }
    void tryCatch2(String s) {
        try {
            s.trim();
            s.length();
        } catch (RuntimeException e) {
        }
    }
    String lostReturn(String s) { s.trim(); return s; }
    BigDecimal lostBig(BigDecimal b) { b.add(b); return b; }
    void twice(String s) { s.trim(); s.trim(); }
    void twoLines(String s) {
        s.trim();
        s.trim();
    }
    void excOwnSide() { new SideExc(); }
    void excInLambda() { Runnable r = () -> new IllegalStateException(); }
    void excLambdaExpr() { Runnable r = () -> { new IllegalStateException(); }; }
    void trimLambda(String s) { Runnable r = () -> s.trim(); }
    void anon() { new Object() { void f(String s) { s.trim(); } }; }
    void inferred(Imm i) { i.withX(1); }
    void inferredPlus(Imm i) { i.plus(i); }
    void selfReturn(Fluent f) { f.set(1); }
    void ternary(String s, boolean b) { String t = b ? s.trim() : s; }
    void forUpdate(String s) { for (int i = 0; i < 3; s.trim()) { i++; } }
    void staticMarked() { Own.make(); }
    void ctorMarked() { new Own(1); }
    void excSuper() { new java.io.IOException("x"); }
    void errorSub() { new AssertionError(); }
    void stackOverflowCall() { new RuntimeException().getMessage(); }
    void excFieldInit() { Throwable t = new IllegalStateException(); }
}

class Own {
    Own() {}
    @javax.annotation.CheckReturnValue Own(int x) {}
    @javax.annotation.CheckReturnValue int jsr() { return 1; }
    @com.google.errorprone.annotations.CheckReturnValue int ep() { return 1; }
    @edu.umd.cs.findbugs.annotations.CheckReturnValue int sb() { return 1; }
    @edu.umd.cs.findbugs.annotations.CheckReturnValue(priority = edu.umd.cs.findbugs.annotations.Priority.LOW) int sbLow() { return 1; }
    @edu.umd.cs.findbugs.annotations.CheckReturnValue(priority = edu.umd.cs.findbugs.annotations.Priority.HIGH) int sbHigh() { return 1; }
    @javax.annotation.CheckReturnValue static int make() { return 1; }
}

class Sub extends Own {
    @Override int jsr() { return 2; }
}

@com.google.errorprone.annotations.CheckReturnValue
class Marked {
    int value() { return 1; }
    @com.google.errorprone.annotations.CanIgnoreReturnValue int ignored() { return 1; }
    void none() {}
}

@javax.annotation.CheckReturnValue
interface Api {
    int call();
}

class SideExc extends RuntimeException {
    static int count;
    SideExc() { count++; }
}

final class Imm {
    private final int x;
    Imm(int x) { this.x = x; }
    Imm withX(int y) { return new Imm(y); }
    Imm plus(Imm o) { return new Imm(x + o.x); }
}

class Fluent {
    int v;
    Fluent set(int x) { v = x; return this; }
}
