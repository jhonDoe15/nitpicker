import java.util.*;
public class Paths {
    void a1(StringBuilder b, String x, String y) {
        b.append("<a>");
        b.append(x);
        b.append(y);
        b.append(y);
    }
    void a2(StringBuilder b, String x, String y) {
        b.append("<a>")
            .append(x)
            .append(y)
            .append(y);
    }
    String a3(String x, String y) {
        StringBuilder b = new StringBuilder();
        b.append("<a>");
        b.append(x);
        b.append(y);
        b.append("t");
        b.append(y);
        return b.toString();
    }
    String a4(boolean q, String y) {
        StringBuilder b = new StringBuilder();
        if (q) { b.append("<a>"); } else { b.append("n"); }
        b.append(y);
        return b.toString();
    }
    String a5(boolean q, String x, String y) {
        StringBuilder b = new StringBuilder();
        b.append(x);
        if (q) { b.append("<a>"); }
        b.append(y);
        return b.toString();
    }
    String a7(List<String> l) {
        StringBuilder b = new StringBuilder();
        b.append("<a>");
        for (String s : l) {
            b.append(s);
            b.append(",");
        }
        b.append(l.get(0));
        return b.toString();
    }
    String a8(String x) {
        StringBuilder b = new StringBuilder("<a>");
        b.append("q");
        b.append(x);
        return b.toString();
    }
    String a9(String x) {
        StringBuilder b = head();
        b.append(x);
        return b.toString();
    }
    static StringBuilder head() { return new StringBuilder().append("<a>"); }
    static void open(StringBuilder b) { b.append("<a>"); }
    String b1(String x) { StringBuilder b = new StringBuilder(); open(b); b.append(x); return b.toString(); }
    String b2(String x) { String s = new StringBuilder().append("<a>").toString(); return new StringBuilder().append(s).append(x).toString(); }
    String b3(String x) { String s = "<a>"; return new StringBuilder().append(s).append(x).toString(); }
    String b4(String x) { StringBuilder b = new StringBuilder(); b.append("<a>"); StringBuilder c = b; c.append(x); return b.toString(); }
    String b5(String x) { StringBuilder b = new StringBuilder(); b.append("<a>"); b = new StringBuilder(); b.append(x); return b.toString(); }
    String b6(String x) { StringBuilder b = new StringBuilder(); b.append("<a>"); b.setLength(0); b.append(x); return b.toString(); }
    String b7(String x) { StringBuilder b = new StringBuilder(); b.append("<a>"); b.insert(0, "z"); b.append(x); return b.toString(); }
    String b8(String x) { StringBuilder b = new StringBuilder(); b.append("<a>"); b.append(x.length()); b.append(x); return b.toString(); }
    String b9(String x) { StringBuilder b = new StringBuilder(); b.append("<a>"); b.append((Object) x); b.append(x); return b.toString(); }
    String c1(String x) { StringBuilder b = new StringBuilder(); b.append("<a>"); b.append(b.length() > 3 ? x : "q"); return b.toString(); }
    String c2(String x) { StringBuilder b = new StringBuilder(); b.append(x + "<a>"); b.append(x); return b.toString(); }
    String c4(String x, boolean q) { StringBuilder b = new StringBuilder(); b.append(q ? "<a>" : "<b>"); b.append(x); return b.toString(); }
    String c5(String x, boolean q) { StringBuilder b = new StringBuilder(); b.append(q ? "<a>" : "b"); b.append(x); return b.toString(); }
    String c6(String x, StringBuilder o) { StringBuilder b = new StringBuilder(); b.append("<a>"); b.append(o); b.append(x); return b.toString(); }
    static final StringBuilder SB = new StringBuilder().append("<a>");
    String c7(String x) { SB.append(x); return ""; }
    String c8(String x) { StringBuilder b = new StringBuilder(); b.append("<a>"); try { b.append(x); } catch (RuntimeException e) { b.append(x); } return b.toString(); }
    String c9(String x) { StringBuilder b = new StringBuilder(); b.append("<a>"); b.append(b.toString()); return b.toString(); }
    String d1(String x) { StringBuilder b = new StringBuilder(); b.append("<a>"); b.append("<b>"); String s = b.toString(); StringBuilder c = new StringBuilder(); c.append(s); c.append(x); return c.toString(); }
}
