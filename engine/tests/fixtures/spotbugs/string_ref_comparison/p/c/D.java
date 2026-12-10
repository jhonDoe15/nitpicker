package p.c;
import java.util.*;
public class D {
  String f; Object of; String own() { return null; } public String toString() { return ""; }
  boolean trim(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return f == p.trim(); }
  boolean strip(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return f == p.strip(); }
  boolean substring(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return f == p.substring(1); }
  boolean lower(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return f == p.toLowerCase(); }
  boolean upper(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return f == p.toUpperCase(); }
  boolean concatm(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return f == p.concat("a"); }
  boolean replace(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return f == p.replace('a', 'b');
  }
  boolean replaceall(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return f == p.replaceAll("a", "b");
  }
  boolean repeat(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return f == p.repeat(2); }
  boolean format(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return f == String.format("%s", p);
  }
  boolean join(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return f == String.join(",", p); }
  boolean valueofo(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return f == String.valueOf(o); }
  boolean valueofi(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return f == String.valueOf(i); }
  boolean valueofcs(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return f == String.valueOf(cs);
  }
  boolean copyvalueof(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return f == String.copyValueOf(cs);
  }
  boolean otostr(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return f == o.toString(); }
  boolean sbtostr(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return f == sb.toString(); }
  boolean itostr(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return f == Integer.toString(i); }
  boolean ntostr(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return f == n.toString(); }
  boolean ownstr(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return f == this.toString(); }
  boolean own(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return f == own(); }
  boolean newstrcs(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return f == new String(cs); }
  boolean newstr(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return f == new String(p); }
  boolean getprop(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return f == System.getProperty("a");
  }
  boolean getname(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return f == o.getClass().getName();
  }
  boolean ptostr(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return f == p.toString(); }
  boolean objtostr(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return f == Objects.toString(o);
  }
  boolean intern(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return f == p.intern(); }
  boolean listget(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return f == new ArrayList<String>().get(0);
  }
  boolean cast(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return f == (String) o; }
  boolean arr(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return f == new String[]{p}[0]; }
}
