package s;
import java.util.*;
public class W {
  static class P {} static class Q {} static class R extends P {}
  static Set<Q> s1(Class<?> a, Map<? super String, Set<Q>> m){ return m.get(a.getName()); }
  static Set<Q> s2(String a, Map<? super String, Set<Q>> m){ return m.get(a); }
  static Set<Q> s3(P a, Map<? super P, Set<Q>> m){ return m.get(a); }
  static Set<Q> s4(Q a, Map<? super P, Set<Q>> m){ return m.get(a); }
  static Q s5(Q a, Map<? super P, Q> m){ return m.get(a); }
  static boolean s6(Q a, Map<? super P, Q> m){ return m.containsKey(a); }
  static boolean s7(P a, Map<? super P, Q> m){ return m.containsKey(a); }
  static boolean s8(String a, List<? super String> m){ return m.contains(a); }
  static boolean s9(P a, List<? super P> m){ return m.contains(a); }
  static boolean s10(R a, List<? super P> m){ return m.contains(a); }
  static boolean s11(P a, List<? super R> m){ return m.contains(a); }
  static boolean s12(Q a, List<? super P> m){ return m.contains(a); }
  static boolean s13(Q a, Map<Q, ? super P> m){ return m.containsValue(a); }
  static boolean s14(P a, Map<Q, ? super P> m){ return m.containsValue(a); }
  static boolean s15(P a, Map<? super Q, Set<P>> m){ return m.containsKey(a); }
  static boolean s16(P a, Map<? extends Q, Set<P>> m){ return m.containsKey(a); }
  static boolean s17(P a, Map<Q, Set<P>> m){ return m.containsKey(a); }
  static Set<P> s18(P a, Map<Q, Set<P>> m){ return m.get(a); }
  static List<P> s19(P a, Map<Q, List<P>> m){ return m.get(a); }
  static Set<P> s20(P a, Map<Q, Set<P>> m, int i){ m.remove(a); return null; }
  static boolean s21(P a, Map<Set<P>, Q> m){ return m.containsKey(a); }
  static boolean s22(P a, Map<Set<P>, Q> m){ return m.containsValue(a); }
  static boolean s23(P a, Map<? super Q, P> m){ return m.containsKey(a); }
  static boolean s24(P a, Map<? super Q, List<? super P>> m){ return m.containsKey(a); }
}
