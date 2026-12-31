package s;
import java.util.*;
class K { static final Integer A = 1000; static final Long L = 5L; static Integer NF = 7; final Integer inst = 4; static final Object OBJ = new Integer(4); static final Integer NEWED = new Integer(5); static final Integer CALLED = Integer.getInteger("x"); public static final Boolean T = Boolean.TRUE; static final Number N = 4; static final Character C = 'c'; static final Double D = 1.0; }
interface Ops { Integer LONG = 4; Integer DOUBLE = 3; }
class R {
  static final Integer OWN = 1000; private final Integer mine = 5; final Integer given; Integer plain = 3;
  R(Integer g){ given = g; }
  boolean a1(Integer x){ return x == K.A; }
  boolean a2(Integer x){ return K.A == x; }
  boolean a3(Object x){ return x == K.A; }
  boolean a4(Object[] x){ return x[0] == Ops.LONG || x[0] == Ops.DOUBLE; }
  boolean a5(Integer x){ return x == K.NF; }
  boolean a6(Integer x, K k){ return x == k.inst; }
  boolean a7(Integer x){ return x == K.OBJ; }
  boolean a8(Integer x){ return x == K.NEWED; }
  boolean a9(Integer x){ return x == K.CALLED; }
  boolean a10(Long x){ return x == K.L; }
  boolean a11(Integer x){ return x == OWN; }
  boolean a12(Integer x){ return x == mine; }
  boolean a13(Integer x){ return x == given; }
  boolean a14(Integer x){ return x == plain; }
  boolean a15(){ return OWN == K.A; }
  boolean a16(Integer x){ return x == K.N; }
  boolean a17(Character x){ return x == K.C; }
  boolean a18(Double x){ return x == K.D; }
  boolean a19(Integer x){ Integer y = K.A; return x == y; }
  boolean a20(Integer x){ if (x != K.A) return true; return false; }
  boolean a21(Integer x){ return x == (Object) K.A; }
  boolean a22(Integer x, boolean b){ Integer y = b ? K.A : OWN; return x == y; }
  boolean a23(Integer x, boolean b){ Integer y = b ? K.A : x; return x == y; }
  boolean a24(Integer x){ return x == K.A && x.equals(K.A); }
  boolean a25(Integer x){ return x.equals(K.A) && x == K.A; }
  boolean a26(Integer x){ return x == K.A || x == OWN; }
  boolean a27(){ return mine == K.A; }
  boolean a28(){ return given == K.A; }
  boolean a29(){ return Integer.valueOf(4) == K.A; }
  boolean a30(){ return new Integer(4) == K.A; }
  boolean a31(Comparable<Integer> x){ return x == K.A; }
  boolean a32(List<Integer> x){ return x.get(0) == K.A; }
  static int cnt; void a33(Integer x){ if (x == K.A) cnt++; else cnt--; }
  <T> boolean a34(T x){ return x == K.A; }
  boolean a35(Integer x){ final Integer q = 1000; return x == q; }
  boolean a36(Integer x){ return x == Integer.valueOf(9); }
  static final Integer BLANK; static { BLANK = 5; }
  boolean a37(Integer x){ return x == BLANK; }
  static Integer get(){ return OWN; }
  boolean a38(Integer x){ return x == get(); }
  boolean a39(Integer x){ return x == mine && x == given; }
  boolean a40(Integer x){ return x == mine || x == x; }
  boolean a41(java.time.LocalDate x){ return x == java.time.LocalDate.MIN; }
  boolean a42(Integer x){ return (x) == (K.A); }
  boolean a43(Boolean x){ return x == K.T; }
}
