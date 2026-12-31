public class Lines { String f;
    void a1(StringBuilder b, String x, String y) { b.append(x); b.append("<a>"); b.append(y); }
    String a2(String[] o) { return o[0] + "<>" + o[1]; }
    String a3(String x, String y) { return x + "<>" + y; }
    String a4(String x, String[] o) { return x + "<a>" + o[1]; }
    String a5(String x, String[] o) { return "<a>" + o[1]; }
    String a6(String x, String[] o) { return o[0] + "<a>" + x; }
    String a7(String x) { return f + "<a>" + x; }
    String a8(String x, String[] o) { StringBuilder b = new StringBuilder(); b.append(o[0]); b.append("<a>"); b.append(o[1]); return b.toString(); }
    String a9(String x) { return "" + x + "<a>" + x; }
    String b1(String x) { return x.trim() + "<a>" + x; }
    String b2(String x) { return
        "<a>"
        + "b"
        + x
        + "c"; }
    String b3(String x) { return
        "<a>"
        + "b"
        + x.trim()
        + "c"; }
    String b4(String x) { return
        "<a>"
        + x.length()
        + x
        + "c"; }
    String b5(String x) { String s = "a" +
        "<b>" +
        x; return s; }
    void b6(String x) { System.out.println("<a>"
        + x
        ); }
    void b7(String x) { foo(3,
        "<a>"
        + x.trim() + x
        ); }
    void foo(int a, String b) { }
    static class Usage {
        static final String TEXT = "roll <keyname> [-provider <provider>]";
        static final String TAG = "a";
    }
    String c1(String x) { StringBuilder b = new StringBuilder(); b.append(Usage.TEXT + ":" + "x"); b.append(x + "c"); return b.toString(); }
    String c2(String x) { return "</" + Usage.TAG + '>' + x; }
}
