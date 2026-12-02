package p;
public class Seq {
    boolean c;
    void seq1() {
        Sink.st(null);
        Sink.keep(null);
    }
    void seq2(Object o) {
        if (c) { o = null; }
        Sink.st(o);
        Sink.keep(o);
    }
    void seq3() {
        Sink.st(null);
        new Sink(null);
    }
    void seq4() {
        new java.io.BufferedReader((java.io.Reader) null);
        new java.io.BufferedReader((java.io.Reader) null);
    }
    void seq5(Object o) {
        if (c) { o = null; }
        Sink.st(o);
        Sink.keep(null);
    }
    void seq6() {
        Sink.keep(null);
        if (c) { Sink.st(null); }
    }
    void seq7() {
        if (c) { Sink.st(null); }
        Sink.keep(null);
    }
    void seq8() {
        if (c) { Sink.st(null); } else { Sink.keep(null); }
    }
    void seq9() {
        Object e = null;
        e.hashCode();
        Sink.keep(null);
    }
    void seq10() {
        Sink.keep(null); Sink.keep(null);
    }
    void seq11() {
        Sink s = null;
        s.free(null);
    }
    void seq12() {
        Object e = null;
        Sink.st(e);
        Sink.keep(e);
    }
}
