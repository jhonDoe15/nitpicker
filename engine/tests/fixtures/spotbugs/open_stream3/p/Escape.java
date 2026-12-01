package p;

import java.io.*;
import java.util.*;

public class Escape {
    static final String NAME = "data.bin";
    InputStream kept;
    static InputStream shared;
    List<InputStream> list = new ArrayList<>();

    int normalClose(String n) throws IOException { FileInputStream in = new FileInputStream(NAME); int b = in.read(); in.close(); return b; }
    int finallyClose(String n) throws IOException { FileInputStream in = new FileInputStream(NAME); try { return in.read(); } finally { in.close(); } }
    int finallyNull(String n) throws IOException { FileInputStream in = null; try { in = new FileInputStream(NAME); return in.read(); } finally { if (in != null) in.close(); } }
    int ifNullOnly(String n) throws IOException { FileInputStream in = new FileInputStream(NAME); if (in != null) { in.close(); } return 0; }
    int closeInCatchOnly(String n) throws IOException { FileInputStream in = new FileInputStream(NAME); try { return in.read(); } catch (IOException e) { in.close(); throw e; } }
    int closeOneBranch(String n, boolean b) throws IOException { FileInputStream in = new FileInputStream(NAME); if (b) { in.close(); } return 0; }
    int closeBothBranches(String n, boolean b) throws IOException { FileInputStream in = new FileInputStream(NAME); if (b) { in.close(); return 1; } in.close(); return 0; }
    int earlyReturn(String n, boolean b) throws IOException { FileInputStream in = new FileInputStream(NAME); if (b) { return 1; } in.close(); return 0; }
    int twrVar(String n) throws IOException { FileInputStream in = new FileInputStream(NAME); try (in) { return in.read(); } }
    void fieldStore(String n) throws IOException { kept = new FileInputStream(NAME); }
    void fieldStoreVia(String n) throws IOException { FileInputStream in = new FileInputStream(NAME); kept = in; }
    void staticStore(String n) throws IOException { FileInputStream in = new FileInputStream(NAME); shared = in; }
    void thisStore(String n) throws IOException { FileInputStream in = new FileInputStream(NAME); this.kept = in; }
    InputStream ret(String n) throws IOException { FileInputStream in = new FileInputStream(NAME); return in; }
    InputStream retWrapped(String n) throws IOException { FileInputStream in = new FileInputStream(NAME); return new BufferedInputStream(in); }
    void argCall(String n) throws IOException { FileInputStream in = new FileInputStream(NAME); consume(in); }
    void consume(InputStream in) {}
    void argCtor(String n) throws IOException { FileInputStream in = new FileInputStream(NAME); new Holder(in); }
    void argStatic(String n) throws IOException { FileInputStream in = new FileInputStream(NAME); Objects.requireNonNull(in); }
    void argThis(String n) throws IOException { FileInputStream in = new FileInputStream(NAME); this.list.add(in); }
    void arr(String n) throws IOException { FileInputStream in = new FileInputStream(NAME); InputStream[] a = new InputStream[1]; a[0] = in; }
    void lam(String n) throws IOException { FileInputStream in = new FileInputStream(NAME); Runnable r = () -> consume(in); r.run(); }
    void cond(String n, boolean b) throws IOException { InputStream in = b ? new FileInputStream(NAME) : null; if (in != null) in.read(); }
    int readOnly(String n) throws IOException { InputStream in = new FileInputStream(NAME); return in.read(); }
    void reassign(String n, String m) throws IOException { FileInputStream in = new FileInputStream(NAME); in = new FileInputStream(m); in.close(); }
    void two(String n, String m) throws IOException { FileInputStream a = new FileInputStream(NAME); FileInputStream b = new FileInputStream(m); a.close(); }
    void twoLines(String n, String m) throws IOException {
        FileInputStream a = new FileInputStream(NAME);
        FileInputStream b = new FileInputStream(m);
        a.read(); b.read();
    }
    void threeLines(String n, String m) throws IOException {
        FileInputStream a = new FileInputStream(NAME);
        FileInputStream b = new FileInputStream(m);
        FileOutputStream c = new FileOutputStream(m);
        a.read(); b.read();
    }
    void wrapInnerLocal(String n) throws IOException { FileInputStream f = new FileInputStream(NAME); BufferedInputStream b = new BufferedInputStream(f); b.close(); }
    void wrapInnerCloseInner(String n) throws IOException { FileInputStream f = new FileInputStream(NAME); BufferedInputStream b = new BufferedInputStream(f); b.read(); f.close(); }
    void wrapInnerNone(String n) throws IOException { FileInputStream f = new FileInputStream(NAME); BufferedInputStream b = new BufferedInputStream(f); b.read(); }
    void wrapInnerLocalLines(String n) throws IOException {
        FileInputStream f = new FileInputStream(NAME);
        BufferedInputStream b = new BufferedInputStream(f);
        b.read();
    }
    void wrapTwoStep(String n) throws IOException {
        FileInputStream f = new FileInputStream(NAME);
        InputStreamReader r = new InputStreamReader(f);
        BufferedReader b = new BufferedReader(r);
        b.read();
    }
    void wrapTwoStepClose(String n) throws IOException {
        FileInputStream f = new FileInputStream(NAME);
        InputStreamReader r = new InputStreamReader(f);
        BufferedReader b = new BufferedReader(r);
        b.close();
    }
    void wrapNonLocal(InputStream in) throws IOException { BufferedInputStream b = new BufferedInputStream(in); b.read(); }
    void closeHelper(String n) throws IOException { FileInputStream in = new FileInputStream(NAME); quietly(in); }
    void quietly(Closeable c) {}
    void closeableVar(String n) throws IOException { FileInputStream in = new FileInputStream(NAME); Closeable c = in; c.close(); }
    void lambdaBody() { Runnable r = () -> { try { FileInputStream in = new FileInputStream("x"); in.read(); } catch (IOException e) { } }; r.run(); }
    Runnable lambdaMaker() { return () -> { try { FileInputStream in = new FileInputStream("x"); in.read(); } catch (IOException e) { } }; }
    static class Holder { Holder(InputStream i) {} }
    class Inner { void m(String n) throws IOException { FileInputStream in = new FileInputStream(NAME); in.read(); } }
    Escape(String n) throws IOException { FileInputStream in = new FileInputStream(NAME); in.read(); }
    int returnRead(String n) throws IOException { return new FileInputStream(NAME).read(); }
    void tmp(String n) throws IOException { new FileInputStream(NAME).close(); }
    void throwAfter(String n) throws IOException { FileInputStream in = new FileInputStream(NAME); throw new IOException(); }
    void loop(String[] ns) throws IOException { for (String n : ns) { FileInputStream in = new FileInputStream(NAME); in.read(); } }
    void loopClosed(String[] ns) throws IOException { for (String n : ns) { FileInputStream in = new FileInputStream(NAME); in.read(); in.close(); } }
    void switchClose(String n, int k) throws IOException { FileInputStream in = new FileInputStream(NAME); switch (k) { case 1: in.close(); break; default: } }
    void whileTrue(String n) throws IOException { FileInputStream in = new FileInputStream(NAME); while (true) { in.read(); } }
}
