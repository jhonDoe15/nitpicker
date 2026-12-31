package s;
import java.util.*;
import java.util.concurrent.*;
class Q { }
interface I { }
class CI implements I { }
class R1 { int v; public boolean equals(Object o){ if (!(o instanceof R1)) return false; return ((R1)o).v==v; } public int hashCode(){return v;} }
class R2 { int v; public boolean equals(Object o){ if (o instanceof Q) return true; if (!(o instanceof R2)) return false; return ((R2)o).v==v; } public int hashCode(){return v;} }
class R3 { int v; public boolean equals(Object o){ return o == this || o.toString().equals(toString()); } public int hashCode(){return v;} }
class R4 { int v; public boolean equals(Object o){ return this == o; } public int hashCode(){return v;} }
class R5 { int v; public boolean equals(Object o){ if (o == null || getClass() != o.getClass()) return false; return ((R5)o).v==v; } public int hashCode(){return v;} }
class R6 { int v; public boolean equals(Object o){ if (o == null || o.getClass() != R6.class) return false; return ((R6)o).v==v; } public int hashCode(){return v;} }
class R7 { int v; public boolean equals(Object o){ try { return ((R7)o).v==v; } catch (ClassCastException e) { return false; } } public int hashCode(){return v;} }
class R8 { int v; public boolean equals(Object o){ return false; } public int hashCode(){return v;} }
class R9 { int v; public boolean equals(Object o){ return true; } public int hashCode(){return v;} }
class R10 { int v; public boolean equals(Object o){ return super.equals(o); } public int hashCode(){return v;} }
class R11 { int v; public boolean equals(Object o){ return Objects.equals(this, o); } public int hashCode(){return v;} }
class R12 { int v; public boolean equals(Object o){ return o instanceof I; } public int hashCode(){return v;} }
class R13 extends R2 { }
class R14 extends R1 { }
class R15 { int v; public boolean equals(Object o){ return o.hashCode() == hashCode(); } public int hashCode(){return v;} }
class R16 { int v; boolean eq(Object o){ return o instanceof Q;} public boolean equals(Object o){ return eq(o); } public int hashCode(){return v;} }
class R17 { int v; public boolean equals(Object o){ return R17.class.isInstance(o) && ((R17)o).v==v; } public int hashCode(){return v;} }
class R18 { int v; public boolean equals(Object o){ return o instanceof Q q && q.hashCode()==v; } public int hashCode(){return v;} }
class R19 { int v; public boolean equals(Object o){ if (o instanceof R19) return ((R19)o).v==v; if (o instanceof String) return o.equals("x"); return false; } public int hashCode(){return v;} }
class R20 extends R1 { public boolean equals(Object o){ return super.equals(o); } public int hashCode(){return v;} }
abstract class R21 { public abstract boolean equals(Object o); public int hashCode(){return 1;} }
class R22 extends R21 { public boolean equals(Object o){ return o instanceof Q; } public int hashCode(){return 1;} }
class R23 { public boolean equals(R23 o){ return true; } public boolean equals(Object o){ return o instanceof R23 && equals((R23)o); } public int hashCode(){return 1;} }
class R24 { public boolean equals(Q o){ return true; } }
class C {
  boolean a1(R1 a, Q b){ return a.equals(b); }
  boolean a2(R2 a, Q b){ return a.equals(b); }
  boolean a3(R3 a, Q b){ return a.equals(b); }
  boolean a4(R4 a, Q b){ return a.equals(b); }
  boolean a5(R5 a, Q b){ return a.equals(b); }
  boolean a6(R6 a, Q b){ return a.equals(b); }
  boolean a7(R7 a, Q b){ return a.equals(b); }
  boolean a8(R8 a, Q b){ return a.equals(b); }
  boolean a9(R9 a, Q b){ return a.equals(b); }
  boolean a10(R10 a, Q b){ return a.equals(b); }
  boolean a11(R11 a, Q b){ return a.equals(b); }
  boolean a12(R12 a, Q b){ return a.equals(b); }
  boolean a13(R13 a, Q b){ return a.equals(b); }
  boolean a14(R14 a, Q b){ return a.equals(b); }
  boolean a15(R15 a, Q b){ return a.equals(b); }
  boolean a16(R16 a, Q b){ return a.equals(b); }
  boolean a17(R17 a, Q b){ return a.equals(b); }
  boolean a18(R18 a, Q b){ return a.equals(b); }
  boolean a19(R19 a, Q b){ return a.equals(b); }
  boolean a20(R20 a, Q b){ return a.equals(b); }
  boolean a21(R21 a, Q b){ return a.equals(b); }
  boolean a22(R22 a, Q b){ return a.equals(b); }
  boolean a23(R23 a, Q b){ return a.equals(b); }
  boolean a24(R24 a, Q b){ return a.equals(b); }
  boolean b1(Q a, R1 b){ return a.equals(b); }
  boolean b2(Q a, R2 b){ return a.equals(b); }
  boolean b9(Q a, R9 b){ return a.equals(b); }
  boolean b12(R12 a, I b){ return a.equals(b); }
  boolean b13(I a, R12 b){ return a.equals(b); }
  boolean b14(R12 a, CI b){ return a.equals(b); }
  boolean b15(R1 a, I b){ return a.equals(b); }
  boolean b19(R19 a, String b){ return a.equals(b); }
  boolean b20(R19 a, Integer b){ return a.equals(b); }
  boolean b21(R2 a, Q b){ return Objects.equals(a, b); }
  boolean b22(R9 a, Integer b){ return a.equals(b); }
  boolean c1(List<? extends Q> a, List<String> b){ return a.equals(b); }
  boolean c2(List<?> a, List<String> b){ return a.equals(b); }
  boolean c3(List a, List<String> b){ return a.equals(b); }
  boolean c4(List<Object> a, List<String> b){ return a.equals(b); }
  boolean c5(List<List<String>> a, List<List<Integer>> b){ return a.equals(b); }
  boolean c6(List<List<String>> a, List<Set<String>> b){ return a.equals(b); }
  boolean c7(List<String> a, List<CharSequence> b){ return a.equals(b); }
  boolean c8(List<I> a, List<Q> b){ return a.equals(b); }
  boolean c9(List<I> a, List<Runnable> b){ return a.equals(b); }
  boolean c10(Map<String,Q> a, Map<String,R1> b){ return a.equals(b); }
  boolean c11(Map.Entry<String,Q> a, Map.Entry<String,R1> b){ return a.equals(b); }
  boolean c12(Collection<Q> a, List<R1> b){ return a.equals(b); }
  boolean c13(ArrayList<Q> a, LinkedList<R1> b){ return a.equals(b); }
  boolean c14(ArrayList<Q> a, ArrayList<R1> b){ return a.equals(b); }
  boolean c15(Comparable<Q> a, Comparable<R1> b){ return a.equals(b); }
  boolean c16(Callable<Q> a, Callable<R1> b){ return a.equals(b); }
  boolean c17(Future<Q> a, Future<R1> b){ return a.equals(b); }
  boolean c18(Iterator<Q> a, Iterator<R1> b){ return a.equals(b); }
  boolean c19(Optional<Q> a, Optional<R1> b){ return a.equals(b); }
  boolean c20(java.util.concurrent.atomic.AtomicReference<Q> a, java.util.concurrent.atomic.AtomicReference<R1> b){ return a.equals(b); }
  <T> boolean c21(List<T> a, List<Q> b){ return a.equals(b); }
  <T extends R1> boolean c22(List<T> a, List<Q> b){ return a.equals(b); }
  boolean c23(List<Integer> a, List<Long> b){ return Objects.equals(a, b); }
  boolean c24(List<int[]> a, List<long[]> b){ return a.equals(b); }
  boolean c25(List<Q[]> a, List<Q> b){ return a.equals(b); }
  boolean c26(Set<Q> a, List<R1> b){ return a.equals(b); }
  boolean c27(Map<String,Q> a, HashMap<R1,Q> b){ return a.equals(b); }
  boolean c28(Map<String,Q> a, HashMap b){ return a.equals(b); }
  boolean c29(Class<Q> a, Class<R1> b){ return a.equals(b); }
  boolean c30(Collection<Q> a, Collection<String> b){ return a.equals(b); }
  boolean c31(Queue<Q> a, Queue<String> b){ return a.equals(b); }
  boolean c32(List<E1> a, List<E2> b){ return a.equals(b); }
  boolean c33(EnumMap<E1,Q> a, EnumMap<E2,Q> b){ return a.equals(b); }
  boolean c34(List<? super Q> a, List<String> b){ return a.equals(b); }
  boolean c35(ThreadLocal<Q> a, ThreadLocal<String> b){ return a.equals(b); }
  boolean c36(Gen<Q> a, Gen<String> b){ return a.equals(b); }
  boolean c37(GenI<Q> a, GenI<String> b){ return a.equals(b); }
  enum E1 { A } enum E2 { A }
}
class Gen<T> { T t; }
interface GenI<T> { }
class GI implements GenI<String> { }
