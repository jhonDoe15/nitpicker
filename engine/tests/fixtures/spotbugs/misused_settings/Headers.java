import javax.servlet.http.*;
public class Headers { String f; static final String S = "*"; static String t = "*";
    void a1(HttpServletResponse r) { r.addHeader("Access-Control-Allow-Origin", "*"); }
    void a2(HttpServletResponse r) { r.setHeader("Access-Control-Allow-Origin", "NULL"); }
    void a3(HttpServletResponse r, HttpServletRequest q) { r.setHeader("Access-Control-Allow-Origin", q.getHeader("Origin")); }
    void a4(HttpServletResponse r, String q) { r.setHeader("Access-Control-Allow-Origin", q); }
    void a5(HttpServletResponse r) { a4(r, "*"); }
    void a6(HttpServletResponse r) { r.setHeader("Access-Control-Allow-Origin", f); }
    void a8(HttpServletResponse r, HttpServletRequest q) { a9(r, q.getHeader("Origin")); }
    void a9(HttpServletResponse r, String q) { r.setHeader("Access-Control-Allow-Origin", q); }
    void b1(HttpServletResponse r, HttpServletRequest q) { String o = q.getHeader("Origin"); r.setHeader("Access-Control-Allow-Origin", o); }
    void b2(HttpServletResponse r, HttpServletRequest q) { String o = q.getHeader("Origin"); if (o != null && o.endsWith("x")) r.setHeader("Access-Control-Allow-Origin", o); }
    void b3(HttpServletResponse r, HttpServletRequest q) { String o = "https://" + q.getServerName(); r.setHeader("Access-Control-Allow-Origin", o); }
    void b4(HttpServletResponse r, HttpServletRequest q, String n) { if (n.equals("Access-Control-Allow-Origin")) r.setHeader(n, "*"); }
    void b5(HttpServletResponse r, String q) { r.setHeader("Access-Control-Allow-Origin", q.trim()); }
    void b6(HttpServletResponse r, String q) { String h = "Access-Control-Allow-Origin"; r.setHeader(h, "*"); }
    void b7(HttpServletResponse r) { r.setHeader("Access-Control-Allow-Origin", System.getProperty("a")); }
    void b8(HttpServletResponse r) { r.setHeader("Access-Control-Allow-Origin", "nullable"); }
    void b9(HttpServletResponse r) { r.setHeader("Access-Control-Allow-Origin", null); }
}
