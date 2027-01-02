package p;
import javax.servlet.http.*;
import java.io.*;
public class Sinks {
  String f; javax.servlet.jsp.JspWriter jw;
  void m0(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    new File(t);
  }
  void m1(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    new File(t, "a");
  }
  void m2(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    new File("a", t);
  }
  void m3(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    new File((File) null, t);
  }
  void m4(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    new FileReader(t);
  }
  void m5(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    new FileWriter(t);
  }
  void m6(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    new FileInputStream(t);
  }
  void m7(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    new FileOutputStream(t);
  }
  void m8(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    new RandomAccessFile(t, "r");
  }
  void m9(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    new PrintWriter(t);
  }
  void m10(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    new PrintStream(t);
  }
  void m11(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    new java.util.Formatter(t);
  }
  void m12(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    java.nio.file.Paths.get(t);
  }
  void m13(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    java.nio.file.Path.of(t);
  }
  void m14(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    File.createTempFile(t, "x");
  }
  void m15(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    File.createTempFile("x", t);
  }
  void m16(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    new java.util.zip.ZipFile(t);
  }
  void m17(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    new java.util.jar.JarFile(t);
  }
  void m18(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    new java.util.logging.FileHandler(t);
  }
  void m19(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    java.net.URI.create(t);
  }
  void m20(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    getClass().getResource(t);
  }
  void m21(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    new FileWriter(t, true);
  }
  void m22(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    new File("x").renameTo(new File(t));
  }
  void m23(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    new PrintWriter(t, "UTF-8");
  }
  void m24(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    new FileReader(t, java.nio.charset.StandardCharsets.UTF_8);
  }
  void m25(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    jw.print(t);
  }
  void m26(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    jw.println((Object) t);
  }
  void m27(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    jw.write(t);
  }
  void m28(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    jw.append(t);
  }
  void m29(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    jw.print(t.toCharArray());
  }
  void m30(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    jw.write(t, 0, 1);
  }
  void m31(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    r.setHeader(t, "v");
  }
  void m32(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    r.addHeader("a", t);
  }
  void m33(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    r.addCookie(new Cookie("a", "b")); Cookie c = new Cookie(t, "v");
  }
  void m34(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    r.sendRedirect(t);
  }
  void m35(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    r.sendError(1, t);
  }
  void m36(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    r.setStatus(1, t);
  }
  void m37(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    r.setContentType(t);
  }
  void m38(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    r.getWriter().write(t);
  }
  void m39(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    r.getWriter().println(t);
  }
  void m40(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    r.getWriter().append(t);
  }
  void m41(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    r.getWriter().print(t);
  }
  void m42(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    new Cookie("a", t).setValue("x");
  }
  void m43(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    Cookie c = new Cookie("a", t);
  }
}
