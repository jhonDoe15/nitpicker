package p.k;
import java.util.*;
public class Q {
  String f; final String ff = new String("q");
  boolean littrim(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return f == "x".trim(); }
  boolean interntrim(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return f == p.intern().trim();
  }
  boolean finaltrim(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return f == ff.trim(); }
  boolean litvalueof(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n)  {
    return f == String.valueOf("x");
  }
  boolean littostr(String p, Object o, int i, char[] cs, StringBuilder sb, Integer n) { return f == "x".toString(); }
}
class Q2 {
    String f;
    boolean loopLit(java.util.List<String> l) {
        String s = "x";
        for (String t : l) {
            s = s.trim();
        }
        return s == f;
    }
    boolean loopPlain(java.util.List<String> l) {
        String s = f;
        for (String t : l) {
            s = s.trim();
        }
        return s == f;
    }
    boolean loopDyn(java.util.List<String> l, String p) {
        String s = p.trim();
        for (String t : l) {
            s = t;
        }
        return s == f;
    }
    boolean loopLitPlain(java.util.List<String> l) {
        String s = "x";
        for (String t : l) {
            s = t;
        }
        return s == f;
    }
    boolean ifLitDyn(boolean c, String p) {
        String s = "x";
        if (c) {
            s = s.trim();
        }
        return s == f;
    }
}
