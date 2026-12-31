import java.util.*;
import java.util.regex.*;
import javax.naming.*;
public class Values {
    String f; StringBuilder fb = new StringBuilder(); static final String K = "k"; static String mut = "m"; final String fin = "x"; final String fip; Values(String p) { fip = p; }
    void a01(StringBuilder b, String x) { b.append("<"); b.append(x); }
    void a02(StringBuilder b, String x) { b.append("<a"); b.append(x); }
    void a03(StringBuilder b, String x) { b.append("</a>"); b.append(x); }
    void a04(StringBuilder b, String x) { b.append("x <a>"); b.append(x); }
    void a05(StringBuilder b, String x) { b.append("<a> x"); b.append(x); }
    void a06(StringBuilder b, String x) { b.append("a > b"); b.append(x); }
    void a07(StringBuilder b, String x) { b.append("a < b"); b.append(x); }
    void a08(StringBuilder b, String x) { b.append("a < b > c"); b.append(x); }
    void a09(StringBuilder b, String x) { b.append("<a href=\""); b.append(x); b.append("\">"); }
    void a10(StringBuilder b, String x) { b.append("<!--"); b.append(x); b.append("-->"); }
    void a11(StringBuilder b, String x) { b.append("<"); b.append("a"); b.append(">"); b.append(x); }
    void a12(StringBuilder b, String x) { b.append('<').append("a").append('>'); b.append(x); }
    void a13(StringBuilder b, String x) { b.append("<a/>"); b.append(x); }
    void a14(StringBuilder b, String x) { b.append("<a b='c'>"); b.append(x); }
    void a15(StringBuilder b, String x) { b.append("<A>"); b.append(x); }
    void a16(StringBuilder b, String x) { b.append("<1>"); b.append(x); }
    void a17(StringBuilder b, String x) { b.append("<>"); b.append(x); }
    void a18(StringBuilder b, String x) { b.append("< a>"); b.append(x); }
    void a19(StringBuilder b, String x) { b.append("<a:b>"); b.append(x); }
    void a20(StringBuilder b, String x) { b.append("<a-b>"); b.append(x); }
    void a21(StringBuilder b, String x) { b.append("<a>\n"); b.append(x); }
    void a22(StringBuilder b, String x) { b.append("\n<a>"); b.append(x); }
    void a23(StringBuilder b, String x) { b.append("\n<a>\n"); b.append(x); }
    void a24(StringBuilder b, String x) { b.append("<a\n>"); b.append(x); }
    void a25(StringBuilder b, String x) { b.append("<?xml?>"); b.append(x); }
    void a26(StringBuilder b, String x) { b.append("<!DOCTYPE a>"); b.append(x); }
    void a27(StringBuilder b, String x) { b.append("List<String>"); b.append(x); }
    void a28(StringBuilder b, String x) { b.append("-> <a>b</a> <c"); b.append(x); }
    void a29(StringBuilder b, String x) { b.append("="); b.append(x); b.append("<a>"); }
    void b01(StringBuilder b, String x) { b.append("<a>"); b.append("t"); b.append(x); }
    void b02(StringBuilder b, String x) { b.append("<a>"); b.append("t"); b.append("u"); b.append("v"); b.append(x); }
    void b03(StringBuilder b, StringBuilder c, String x) { b.append("<a>"); c.append(x); }
    void b04(StringBuilder b, String x) { b.append("<a>"); b.append(f); }
    void b05(StringBuilder b, String x) { b.append("<a>"); b.append(K); }
    void b06(StringBuilder b, String x) { b.append("<a>"); b.append(mut); }
    void b07(StringBuilder b, String x) { b.append("<a>"); b.append(fin); }
    void b08(StringBuilder b, String x) { b.append("<a>"); b.append(x.trim()); }
    void b09(StringBuilder b, String x) { b.append("<a>"); b.append(x.replace("<", "&lt;")); }
    void b10(StringBuilder b, int x) { b.append("<a>"); b.append(String.valueOf(x)); }
    void b11(StringBuilder b, int x) { b.append("<a>"); b.append(Integer.toString(x)); }
    void b12(StringBuilder b, String x) { b.append("<a>"); b.append(esc(x)); }
    void b13(StringBuilder b, Object x) { b.append("<a>"); b.append(x.toString()); }
    void b14(StringBuilder b, Class<?> x) { b.append("<a>"); b.append(x.getName()); }
    void b15(StringBuilder b, String x) { b.append("<a>"); String y = "q"; b.append(y); }
    void b16(StringBuilder b, String x, boolean q) { b.append("<a>"); b.append(q ? "a" : "b"); }
    void b17(StringBuilder b, CharSequence x) { b.append("<a>"); b.append(x); }
    void b18(StringBuilder b, StringBuffer x) { b.append("<a>"); b.append(x); }
    void b19(StringBuilder b, char[] x) { b.append("<a>"); b.append(x); }
    void b20(StringBuffer b, String x) { b.append("<a>"); b.append(x); }
    void b21(StringBuilder b, String x) { b.append("<a>"); b.append(getClass().getSimpleName()); }
    void b22(StringBuilder b, String x) { b.append("<a>"); System.out.println(x); b.append(x); }
    void b23(StringBuilder b, String x) { b.append("<a>"); foo(b); b.append(x); }
    void b24(StringBuilder b, String x) { fb.append("<a>"); fb.append(x); }
    void b25(StringBuilder b, String x, boolean q) { if (q) { b.append("<a>"); } else { b.append(x); } }
    void b26(StringBuilder b, String x, boolean q) { if (q) { b.append("<a>"); } b.append(x); }
    void b27(StringBuilder b, String x) { b.append("<a>"); b.append("</a>"); b.append(x); }
    void b28(StringBuilder b, String x) { b.append("<a>"); b.append(x); b.append(x); b.append(x); }
    void b29(StringBuilder b, String x) {
        b.append("<a>");
        b.append(x);
        b.append("</a>");
        b.append(x);
        b.append("<a>");
        b.append(x);
    }
    void b30(StringBuilder b, String x) { b.append("<a>" + x); }
    void b31(StringBuilder b, String x) { b.append("<a>").append(1).append('c').append(2L).append(x); }
    void b32(StringBuilder b, Enum<?> x) { b.append("<a>"); b.append(x.name()); }
    void b33(StringBuilder b, String x) { b.append("<a>"); Runnable r = () -> b.append(x); }
    void b34(StringBuilder b, String x) { b.append("<a>"); b.append(esc2(x)); }
    void b35(StringBuilder b, String x) { for (int i = 0; i < 3; i++) { b.append(x); b.append("<a>"); } }
    void b36(StringBuilder b, String x) { b.append(f); b.append("<a>"); b.append(fip); }
    void b37(StringBuilder b, String x) { b.append("<a>"); b.append(System.getProperty("x")); }
    void b38(StringBuilder b, String x) { b.append("<a>"); b.append(new String("x")); }
    void b39(StringBuilder b, String x) { b.append("<a>"); b.append(two("x")); }
    static String priv(String x) { return x; }
    void b40(StringBuilder b, String x) { b.append("<a>"); b.append(priv("x")); }
    private void b41(StringBuilder b, String x) { b.append("<a>"); b.append(x); }
    void b42(StringBuilder b, String x) { b41(b, "safe"); }
    void b43(Appendable b, String x) throws Exception { b.append("<a>"); b.append(x); }
    void b44(java.io.StringWriter b, String x) { b.append("<a>"); b.append(x); }
    String two(String x) { return x; }
    void foo(StringBuilder b) { b.append("q"); }
    String esc(String x) { return x.replace("<", "&lt;"); }
    static String esc2(String x) { StringBuilder s = new StringBuilder(); for (char c : x.toCharArray()) { if (c == '<') s.append("&lt;"); else s.append(c); } return s.toString(); }
    static final Pattern P = Pattern.compile("a");
    String getF() { return f; }
}
