package p;
import play.api.mvc.*;
import javax.servlet.http.HttpServletRequest;
public class K extends Controller {
  static final String PLAIN = "text/plain";
  static final String HTML_TYPE = "text/html";
  Object m7(String s, Result r, HttpServletRequest q) { return Ok().apply(q.getParameter("a"), null).as("text/html"); }
  Object m8(String s, Result r, HttpServletRequest q) { return Ok().apply("x", null).as("text/html"); }
  Object m9(String s, Result r, HttpServletRequest q) { return Ok().apply("x" + s, null).as("text/html"); }
  Object m10(String s, Result r, HttpServletRequest q) { return r.as(PLAIN); }
  Object m11(String s, Result r, HttpServletRequest q) { return r.as(HTML_TYPE); }
  Object m12(String s, Result r, HttpServletRequest q) { Result a = Ok().apply("x", null); return a.as("text/html"); }
  Object m14(String s, Result r, HttpServletRequest q) { Object o = s; return Ok().apply(o, null).as("text/html"); }
  Object m15(String s, Result r, HttpServletRequest q) { return Ok().apply(String.valueOf(1), null).as("text/html"); }
  Object m16(String s, Result r, HttpServletRequest q) { return make().as("text/html"); }
  Object m17(String s, Result r, HttpServletRequest q) { return s.isEmpty() ? r.as("Text/Html") : null; }
  Result make() { return Ok().apply("x", null); }
}