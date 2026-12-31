public class Res { static class N1 { Object a() { return getClass().getResource("a"); } }
 public static class N2 { Object a() { return getClass().getResource("a"); } }
 public static class N3 { Object a() { return getClass().getResource("/a"); } }
 public static class N4 { Object a() { return getClass().getResourceAsStream("a"); } }
 public static class N5 { Object a(String x) { return getClass().getResource(x); } }
 public static class N6 { Object a(String x) { return getClass().getResource("a" + x); } }
 public static class N7 { Object a(String x) { return getClass().getResource("/a" + x); } }
 public static class N8 { Object a() { Class<?> c = getClass(); return c.getResource("a"); } }
 public static class N9 { Object a(Object o) { return o.getClass().getResource("a"); } }
 public static final class M1 { Object a() { return getClass().getResource("a"); } }
 public static abstract class M2 { Object a() { return getClass().getResource("a"); } }
 public static class M3 { private Object a() { return getClass().getResource("a"); } }
 public static class M4 { public final Object a() { return getClass().getResource("a"); } }
 public static class M5 { private M5() { } Object a() { return getClass().getResource("a"); } }
 public static class M6 { M6() { getClass().getResource("a"); } }
 public static class M7 { Object a() { return M7.class.getResource("a"); } }
 public static class M8 { static final String N = "/a"; Object a() { return getClass().getResource(N); } }
 public static class M9 { static String n = "/a"; Object a() { return getClass().getResource(n); } }
 public enum K1 { A; Object a() { return getClass().getResource("a"); } }
 public enum K2 { A { }; Object a() { return getClass().getResource("a"); } }
 public record K3(int x) { Object a() { return getClass().getResource("a"); } }
 public interface K4 { default Object a() { return getClass().getResource("a"); } }
 protected static class K5 { Object a() { return getClass().getResource("a"); } }
 private static class K6 { Object a() { return getClass().getResource("a"); } }
 public static class K7 { Runnable a() { return () -> getClass().getResource("a"); } }
 public static class K8 { Object a() { return this.getClass().getResourceAsStream("a"); } }
 public class K9 { Object a() { return Res.this.getClass().getResource("a"); } }
 public static class L1 extends N2 { }
 public static class L2 { Object a() { return getClass().getResource("a"); } }
 public static class L3 { Object a() { return getClass().getResource("a"); } static class Q extends L3 {} }
 public static class L4 { Object a() { System.out.println("/x"); Object o = getClass(); return ((Class) o).getResource("a"); } }
 public static class L5 { Object a() { return getClass().getResource("a"); } Object b() { return getClass().getResource("b"); } }
 public static class L6 { Object a() { return super.getClass().getResource("a"); } }
 public static class L7 { Object a() { return getClass().getResource("a"); } }
}
class Zother extends Res.L7 { }
