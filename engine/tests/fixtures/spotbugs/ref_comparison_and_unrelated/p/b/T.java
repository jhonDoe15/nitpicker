package p.b;
import java.util.*;
public class T {
  String f; Object of; Integer fi; static Integer m; static Long l; static Double d;
  boolean num_int(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return (Number) o == n; }
  boolean cmp_int(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return (Comparable<?>) o == n; }
  boolean ser_int(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (java.io.Serializable) o == n;
  }
  boolean num_long(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return (Number) o == l; }
  boolean int_double(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) n == (Object) d;
  }
  boolean obj_bool(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return o == (Boolean) of; }
  boolean bool_int(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) (Boolean) o == (Object) n;
  }
  boolean str_bool(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) p == (Object) (Boolean) o;
  }
  boolean c1_c2(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) (C1) o == (Object) (C2) of;
  }
  boolean c1_i1(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) (C1) o == (Object) (I1) of;
  }
  boolean f1_i1(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) (F1) o == (Object) (I1) of;
  }
  boolean i1_i2(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) (I1) o == (Object) (I2) of;
  }
  boolean i3_i1(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) (I3) o == (Object) (I1) of;
  }
  boolean c3_i2(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) (C3) o == (Object) (I2) of;
  }
  boolean c4_i1(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) (C4) o == (Object) (I1) of;
  }
  boolean a1_i1(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) (A1) o == (Object) (I1) of;
  }
  boolean e1_i1(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) (E1) o == (Object) (I1) of;
  }
  boolean r1_i1(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) (R1) o == (Object) (I1) of;
  }
  boolean e1_c1(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) (E1) o == (Object) (C1) of;
  }
  boolean c1_str(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) (C1) o == (Object) p;
  }
  boolean i1_str(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) (I1) o == (Object) p;
  }
  boolean i1_list(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) (I1) o == (Object) (List<?>) of;
  }
  boolean thread_runnable(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) (Thread) o == (Object) (Runnable) of;
  }
  boolean alist_list(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) (ArrayList<?>) o == (Object) (List<?>) of;
  }
  boolean alist_set(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) (ArrayList<?>) o == (Object) (Set<?>) of;
  }
  boolean str_cs(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) p == (Object) (CharSequence) of;
  }
  boolean sb_cs(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) sb == (Object) (CharSequence) of;
  }
  boolean int_ser(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) n == (Object) (java.io.Serializable) of;
  }
  boolean str_ser(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) p == (Object) (java.io.Serializable) of;
  }
  boolean c1_ser(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) (C1) o == (Object) (java.io.Serializable) of;
  }
  boolean f1_ser(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) (F1) o == (Object) (java.io.Serializable) of;
  }
  boolean c1_cloneable(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) (C1) o == (Object) (Cloneable) of;
  }
  boolean arr_ser(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) cs == (Object) (java.io.Serializable) of;
  }
  boolean arr_cloneable(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) cs == (Object) (Cloneable) of;
  }
  boolean arr_i1(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) cs == (Object) (I1) of;
  }
  boolean iarr_oarr(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) cs == (Object) (Object[]) of;
  }
  boolean c1arr_c2arr(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) (C1[]) o == (Object) (C2[]) of;
  }
  boolean i1arr_i2arr(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) (I1[]) o == (Object) (I2[]) of;
  }
  boolean i1arr_c1arr(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) (I1[]) o == (Object) (C1[]) of;
  }
}
