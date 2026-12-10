package p.a;
import java.util.*;
public class T {
  String f; Object of; Integer fi; static Integer m; static Long l;
  boolean s_cs(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return p == (CharSequence) sb; }
  boolean cs_s(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return (CharSequence) sb == p; }
  boolean s_cmp(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return p == (Comparable<?>) n; }
  boolean s_int(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return (Object) p == (Object) n; }
  boolean s_sb(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return (Object) p == (Object) sb; }
  boolean s_runnable(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) p == (Runnable) o;
  }
  boolean list_runnable(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (List<?>) o == (Runnable) o;
  }
  boolean list_map(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (List<?>) o == (Map<?, ?>) of;
  }
  boolean alist_runnable(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return new ArrayList<String>() == (Runnable) o;
  }
  boolean alist_hmap(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) new ArrayList<String>() == new HashMap<String, String>();
  }
  boolean int_int(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return n == m; }
  boolean int_long(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) n == (Object) l;
  }
  boolean int_num(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return n == (Number) l; }
  boolean int_obj(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return n == o; }
  boolean obj_int(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return o == n; }
  boolean int_lit(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return n == Integer.valueOf(5); }
  boolean int_null(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return n == null; }
  boolean short_short(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Short) o == (Short) of;
  }
  boolean char_char(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Character) o == (Character) of;
  }
  boolean byte_byte(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return (Byte) o == (Byte) of; }
  boolean float_float(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Float) o == (Float) of;
  }
  boolean bool_bool(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Boolean) o == (Boolean) of;
  }
  boolean int_field(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return n == fi; }
  boolean int_box(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return n == (Integer) 5; }
  boolean int_cmp(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return n == (Comparable<?>) o; }
  boolean date_date(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return (Date) o == (Date) of; }
  boolean bd_bd(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (java.math.BigDecimal) o == (java.math.BigDecimal) of;
  }
  boolean bi_bi(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (java.math.BigInteger) o == (java.math.BigInteger) of;
  }
  boolean enum_enum(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Thread.State) o == (Thread.State) of;
  }
  boolean cls_cls(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return o.getClass() == of.getClass();
  }
  boolean arr_arr(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) new int[0] == (Object) new long[0];
  }
  boolean sarr_iarr(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) new String[0] == (Object) new Integer[0];
  }
  boolean arr_obj(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) new int[0] == (Object) sb;
  }
  boolean thr_str(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object) new Thread() == (Object) p;
  }
  boolean oarr_sarr(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return (Object[]) o == (String[]) of;
  }
  boolean eq_unrel(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return p.equals(n); }
  boolean eq_unrel2(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return sb.equals(p); }
  boolean eq_list_str(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return ((List<?>) o).equals(p);
  }
  boolean eq_ifaces(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return ((List<?>) o).equals((Map<?, ?>) of);
  }
  boolean eq_arr(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return new int[0].equals(new int[0]);
  }
  boolean eq_arr_nonarr(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return new int[0].equals(p);
  }
  boolean eq_arr_incompat(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return new int[0].equals(new long[0]);
  }
  boolean eq_null(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return p.equals(null); }
  boolean eq_obj_null(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return Objects.equals(p, null);
  }
  boolean eq_int_long(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return n.equals(l); }
}
