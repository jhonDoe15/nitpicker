package p;
import java.io.*;
import java.util.*;
public class Cases {
    Sink sink = new Sink();
    Face face = new FaceImpl();
    Other other = new Other();
    boolean c;
    Object f;
    @Nullable Object nul() { return null; }

    void literal() { Sink.st(null); }
    void tested(Object o) { if (o == null) { Sink.st(o); } }
    void maybe(Object o) { if (c) { o = null; } Sink.st(o); }
    void result() { Sink.st(nul()); }
    void resultLocal() { Object o = nul(); Sink.st(o); }
    void constructor() { new Sink(null); }
    void constructorMaybe() { Object o = nul(); new Sink(o); }
    void finalMethod() { sink.fin(null); }
    void finalMethodMaybe() { Object o = nul(); sink.fin(o); }
    void freeMethod() { sink.free(null); }
    void freeMethodMaybe() { Object o = nul(); sink.free(o); }
    void overridden() { sink.over(null); }
    void overriddenMaybe() { Object o = nul(); sink.over(o); }
    void interfaceStatic() { Face.make(null); }
    void interfaceDefault() { face.dflt(null); }
    void otherFile() { Other.ext(null); }
    void otherFileMaybe() { Object o = nul(); Other.ext(o); }
    void otherFileInstance() { other.inst(null); }
    void otherFileInstanceMaybe() { Object o = nul(); other.inst(o); }
    void multiLine() {
        Sink.st(
            null
        );
    }
    void multiLineCall() {
        Sink
            .st(
                null);
    }
    void derefAfter(Object o) { if (o == null) { Sink.st(o); } o.hashCode(); }
    void derefBefore(Object o) { if (o == null) { o.hashCode(); Sink.st(o); } }
    void twoArgs() { sink.twice(null, null); }
    void twoArgsSecond() { sink.twice("a", null); }
    void twoSites(Object o) { if (o == null) { Sink.st(o); Sink.keep(o); } }
    void varargs() { Sink.va(null, null); }
    void lambda() { Runnable r = () -> Sink.st(null); r.run(); }
    void lambdaMaybe() { Object o = nul(); Runnable r = () -> Sink.st(o); r.run(); }
    void field() { Object o = f; if (o == null) { Sink.st(o); } }
    void inTry() { try { Sink.st(null); } catch (RuntimeException e) { } }
    void sameCallTwice() { Sink.st(null); Sink.st(null); }

    void jdkReader() throws IOException { new BufferedReader((Reader) null); }
    void jdkReaderMaybe() { Reader r = (Reader) nul(); new BufferedReader(r); }
    void jdkBytes() throws IOException { byte[] b = (byte[]) nul(); new ByteArrayInputStream(b); }
    void jdkWrite(BufferedWriter w) throws IOException { w.write((String) null); }
    void jdkWriteMaybe(BufferedWriter w) throws IOException { String s = (String) nul(); w.write(s); }
    void jdkStatic() { Object o = nul(); Objects.requireNonNull(o); }
    void jdkString() { String s = (String) nul(); "x".concat(s); }
    void jdkStringBuilder() { StringBuilder sb = new StringBuilder(); String s = (String) nul(); sb.append(s); }
    void jdkInteger() { Integer.parseInt((String) nul()); }
    void maybeVirtual(Object o) { if (c) { o = null; } sink.free(o); }
    void maybeFinal(Object o) { if (c) { o = null; } sink.fin(o); }
    void maybeConstructor(Object o) { if (c) { o = null; } new Sink(o).nul(); }
    void maybeOtherFile(Object o) { if (c) { o = null; } Other.ext(o); }
    void maybeOverridden(Object o) { if (c) { o = null; } sink.over(o); }
    void maybeSuper(Object o) { if (c) { o = null; } super.hashCode(); Sink.keep(o); }
    void maybeJdkStatic(String s) { if (c) { s = null; } Integer.parseInt(s); }
    void maybeJdkVirtual(String s) { if (c) { s = null; } "x".concat(s).length(); }
    void maybeJdkConstructor(String s) { if (c) { s = null; } new java.io.StringReader(s).hashCode(); }
    void jdkVirtualDefinite() { "x".concat(null).length(); }
    void jdkConstructorDefinite() { new java.io.StringReader((String) null).hashCode(); }
    void nonNullPassed(Object o) { if (o != null) { Sink.st(o); } }
    void reassigned(Object o) { if (o == null) { o = "x"; } Sink.st(o); }
    void afterCheckExit(Object o) { if (o == null) { return; } Sink.st(o); }
    void definiteThenMaybe(Object o) { Object p = null; if (c) { p = "x"; } Sink.st(p); }
    void secondArg(Object o) { if (c) { o = null; } sink.twice("a", o); }
    void staticLambdaRef() { Runnable r = Cases::lambdaTarget; r.run(); }
    static void lambdaTarget() { Sink.st(null); }
    void anonymous() { new Thread() { public void run() { Sink.st(null); } }.start(); }
    void thisCall() { Sink.keep(this); }
    void cast() { Sink.st((Object) null); }
    void ternary(boolean b) { Sink.st(b ? null : null); }
    void ternaryMaybe(boolean b) { Sink.st(b ? null : "x"); }
    void staticField() { Sink.st(nullField); }
    static Object nullField = null;
    void assignInline() { Object o; Sink.st(o = null); }
    void inLoop() { for (int i = 0; i < 2; i++) { Sink.st(null); } }
    void inSwitch(int k) { switch (k) { case 1: Sink.st(null); break; default: break; } }
    void insideSynchronized() { synchronized (this) { Sink.st(null); } }
    FaceImpl impl = new FaceImpl();
    void defaultOnImpl() { impl.dflt(null); }
    void implDefinite() { impl.run(null); }
    void jdkValueOf() { Integer.valueOf((String) null); }
    void jdkStringValueOf() { String.valueOf((char[]) null); }
    void jdkMaybeLong(String s) { if (c) { s = null; } Long.parseLong(s); }
    void jdkMaybeValueOf(String s) { if (c) { s = null; } Integer.valueOf(s); }
}
