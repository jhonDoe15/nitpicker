import jakarta.servlet.http.*;
public class Jakarta {
    void a1(HttpServletResponse r) { r.addHeader("Access-Control-Allow-Origin", "*"); }
    void a2(HttpServletResponse r) { r.setHeader("Access-Control-Allow-Origin", "NULL"); }
    void a3(HttpServletResponse r, HttpServletRequest q) { r.setHeader("Access-Control-Allow-Origin", q.getHeader("Origin")); }
    void a4(HttpServletResponse r, String q) { r.setHeader("Access-Control-Allow-Origin", q); }
}
