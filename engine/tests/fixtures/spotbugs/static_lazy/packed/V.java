package packed;
import java.lang.reflect.Method;
import java.util.*;
import java.util.concurrent.atomic.*;
public class V { static Method m, v; static Object o, o2; static List<String> l;
  static Object in() { return null; } static Object in(Object x) { return null; } static Object vin(Object... x) { return null; }
  static Object a() { if (o == null) { o = in(); o2 = o.toString(); } return o2; }
  static Object b() { if (o == null) { o = in(); o2 = in(); } return o.toString(); }
  static Object c() { if (o == null) { o = in(); o.toString(); } return o2; }
  static Object d() { if (o == null) { o = vin(); o2 = o.toString(); } return o2; }
  static Object e() { if (o == null) { o = vin(); o2 = vin(o); } return o2; }
  static Object f() { if (o == null) { o = in(); o2 = vin(o); } return o2; }
  static Object g() { if (o == null) { o = new Object(); o2 = in(o); } return o2; }
  static Object h() throws Exception { if (m == null) { m = Object.class.getMethod("a"); v = m; } return v; }
  static Object i() throws Exception { if (m == null) { m = Object.class.getMethod("a"); } return m.getReturnType(); }
  static Object j() throws Exception { if (m == null) { m = Object.class.getMethod("a"); v = m.getReturnType().getMethod("v"); } return v; }
  static Object k() throws Exception { if (m == null) { m = Object.class.getMethod("a"); v = m.getReturnType().getMethod("v"); } return m.hashCode(); }
  static Object n() throws Exception { if (o == null) { o = vin(new Object[0]); o2 = o.toString(); } return o2; }
  static Object p() throws Exception { if (l == null) { l = Arrays.asList("a"); l.add("b"); } return l; }
}
