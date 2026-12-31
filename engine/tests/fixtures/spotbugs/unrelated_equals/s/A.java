package s;
import java.util.*;
class P { }
class Q { }
class PE { int a; public boolean equals(Object o){ return o instanceof PE && ((PE)o).a==a; } public int hashCode(){return a;} }
class QE { int a; public boolean equals(Object o){ return o instanceof QE && ((QE)o).a==a; } public int hashCode(){return a;} }
class PS extends P { }
class PT extends P { }
class PES extends PE { }
class PET extends PE { }
final class F { }
interface I { }
interface J { }
interface K extends I { }
class IJ implements I, J { }
interface M { }
interface N { }
class CI implements I { }
class CN { }
class CNS extends CN implements N { }
abstract class AB { }
enum E1 { A, B }
enum E2 { A, B }
enum E3 implements I { A }
class LooseEq { public boolean equals(Object o){ return o instanceof String; } public int hashCode(){return 1;} }
public class A {
  boolean f1(P p, Q q){ return p.equals(q); }
  boolean f2(PE p, QE q){ return p.equals(q); }
  boolean f3(P p, PS q){ return p.equals(q); }
  boolean f4(PS p, PT q){ return p.equals(q); }
  boolean f5(PES p, PET q){ return p.equals(q); }
  boolean f6(String s, Integer i){ return s.equals(i); }
  boolean f7(Integer s, Long i){ return s.equals(i); }
  boolean f8(int i, String s){ return s.equals(i); }
  boolean f9(I i, J j){ return i.equals(j); }
  boolean f10(M i, N j){ return i.equals(j); }
  boolean f11(I i, M j){ return i.equals(j); }
  boolean f12(P i, I j){ return i.equals(j); }
  boolean f13(I i, P j){ return i.equals(j); }
  boolean f14(F i, I j){ return i.equals(j); }
  boolean f15(I i, F j){ return i.equals(j); }
  boolean f16(CN i, N j){ return i.equals(j); }
  boolean f17(CN i, M j){ return i.equals(j); }
  boolean f18(E1 i, E2 j){ return i.equals(j); }
  boolean f19(E1 i, I j){ return i.equals(j); }
  boolean f20(E3 i, J j){ return i.equals(j); }
  boolean f21(String[] i, String j){ return i.equals(j); }
  boolean f22(String i, String[] j){ return i.equals(j); }
  boolean f23(String[] i, String[] j){ return i.equals(j); }
  boolean f24(String[] i, Integer[] j){ return i.equals(j); }
  boolean f25(int[] i, long[] j){ return i.equals(j); }
  boolean f26(int[] i, int[] j){ return i.equals(j); }
  boolean f27(int[] i, String[] j){ return i.equals(j); }
  boolean f28(Object i, String[] j){ return i.equals(j); }
  boolean f29(String[] i, Object j){ return i.equals(j); }
  boolean f30(Object[] i, String[] j){ return i.equals(j); }
  boolean f31(int[][] i, int[] j){ return i.equals(j); }
  boolean f32(int[] i, Object[] j){ return i.equals(j); }
  boolean f33(List<String> i, Set<String> j){ return i.equals(j); }
  boolean f34(ArrayList<String> i, HashSet<String> j){ return i.equals(j); }
  boolean f35(List<String> i, String j){ return i.equals(j); }
  boolean f36(String i, List<String> j){ return i.equals(j); }
  boolean f37(StringBuilder i, String j){ return j.equals(i); }
  boolean f38(CharSequence i, Integer j){ return j.equals(i); }
  boolean f39(LooseEq i, String j){ return i.equals(j); }
  boolean f40(String j, LooseEq i){ return j.equals(i); }
  boolean f41(P p, Q q){ return Objects.equals(p, q); }
  boolean f42(String p, Integer q){ return Objects.equals(p, q); }
  boolean f43(String[] p, String[] q){ return Objects.equals(p, q); }
  boolean f44(String p, int q){ return Objects.equals(p, q); }
  boolean f45(Class<?> p, String q){ return p.equals(q); }
  boolean f46(Comparable<String> p, Integer q){ return p.equals(q); }
  boolean f47(Map<String,String> p, Collection<String> q){ return p.equals(q); }
  boolean f48(AB p, I q){ return p.equals(q); }
  boolean f49(AB p, P q){ return p.equals(q); }
  <T extends P> boolean f50(T p, Q q){ return p.equals(q); }
  <T> boolean f51(T p, Q q){ return p.equals(q); }
  boolean f52(java.util.Date p, java.sql.Timestamp q){ return p.equals(q); }
  boolean f53(java.util.Date p, java.util.Calendar q){ return p.equals(q); }
  boolean f54(Runnable p, java.util.concurrent.Callable<String> q){ return p.equals(q); }
  boolean f55(Runnable p, I q){ return p.equals(q); }
  boolean f56(Integer p, Character q){ return p.equals(q); }
  boolean f57(Boolean p, String q){ return p.equals(q); }
  boolean f58(Object p, String q){ return p.equals(q); }
  boolean f59(char p, String q){ return q.equals(p); }
  boolean f60(Integer p){ return p.equals(3L); }
  boolean f61(String p){ return "x".equals(new StringBuilder(p)); }
  boolean f62(P p){ return p.equals("x"); }
  boolean f63(P p){ return "x".equals(p); }
  boolean f64(IJ p, I j){ return p.equals(j); }
  boolean f65(Number p, String j){ return p.equals(j); }
  boolean f66(Object[] p, List<String> j){ return p.equals(j); }
}
