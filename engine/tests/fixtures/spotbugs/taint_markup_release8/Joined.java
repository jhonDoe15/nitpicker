import java.util.*;
public class Joined { String f; static final String K = "<k>";
    String a1(String x) { return "<a>" + x + "</a>"; }
    String a2(String x) { return "<a>" + x; }
    String a3(String x) { return x + "<a>"; }
    String a4(String x) { return "<a" + x + ">"; }
    String a5(String x) { return "<a" + ">" + x; }
    String a6(int x) { return "<a>" + x; }
    String a7(Object x) { return "<a>" + x; }
    String a8(String x, String y) { return "<a>" + x + "</a>" + y; }
    String a9(String x, String y) { return
        "<a>" + x
        + "</a>" + y; }
    String b1(String x) { String s = "<a>"; s = s + x; return s; }
    String b2(String x) { String s = "<a>"; s += x; return s; }
    String b3(String x) { return K + x; }
    String b4(String x, int i) { return i + "<a>" + x; }
    String b5(String x, int i) { return "a" + i + "<a>" + (i + 1) + x; }
    void b6(StringBuilder b, String x) { b.append("<a>" + x + "</a>"); }
    void b7(StringBuilder b, String x) { b.append("<a>").append("n" + x); }
    void b8(StringBuilder b, String x) { b.append("<a>" + "n").append(x); }
    String b9(String x) { return "<a>" + f + "</a>"; }
    String c1(char x) { return "<a>" + x + "</a>" + this; }
    void c2(String x) { throw new IllegalStateException("Expected <a> but got " + x); }
    String c3(String x) { return "<a>" + x.trim() + "</a>"; }
    String c4(String x) { return "<a>" + ("b" + x) + "</a>"; }
    String c5(String x) { return x + (x + "<a>") + x; }
    String c6(boolean x, String y) { return "<a>" + (x ? "a" : "b") + (x ? y : "b"); }
    String c7(StringBuilder y) { return "<a>" + y; }
    String c8(String y) { return "<a>" + "s".concat(y); }
    String c9(CharSequence y) { return "<a>" + y; }
}
