package p;
import java.util.regex.*;
public class Changes {
  static final Pattern P = Pattern.compile("a"); String f, g; Changes o; static String sf;
  void lines(String s) {
    P.matcher(s)
        .matches();
    Object x =
        s.replace("a", "b");
    Object y = s.replaceAll("a", "b");
  }
  void chars(String s) { P.matcher(s); s.replace('a', 'b'); }
  void reassigned(String s) {
    P.matcher(s);
    s = s.replace("a", "b");
    s = s.replace("c", "d");
  }
  void otherField(Changes k) { P.matcher(f); o.f.replace("a", "b"); }
  void otherObj(Changes k) { P.matcher(k.f); f.replace("a", "b"); }
  void sameChain(Changes k) { P.matcher(k.f); k.f.replace("a", "b"); }
  void statics() { P.matcher(sf); Changes.sf.replace("a", "b"); }
  String get() { return f; }
  void call() { P.matcher(get()); get().replace("a", "b"); }
  void between(String s) {
    s.replace("a", "b");
    P.matcher(s);
  }
  void both(String s) {
    s.replace("a", "b");
    P.matcher(s);
    s.replace("a", "b");
  }
  void seq(CharSequence c, String s) { P.matcher(s); CharSequence q = s; ((String) c).replace("a", "b"); q.toString().replace("a", "b"); }
  void elsewise(String s, boolean b) { if (b) { P.matcher(s); } else { s.replace("a", "b"); } }
  void cond(String s, boolean b) { String t = b ? s : ""; P.matcher(t); t.replace("a", "b"); }
  void parens(String s) { P.matcher((s)); (s).replace("a", "b"); }
  void builder(StringBuilder b) { P.matcher(b); b.replace(0, 1, "x"); }
  void arr(String[] a) { P.matcher(a[0]); a[0].replace("a", "b"); }
  void strings(String s) { s.matches("a"); Pattern.matches("a", s); s.replace("a", "b"); }
  void others(String s, String t) { P.matcher(s); s.toLowerCase(); s.trim(); s.substring(1); t.replace("a", "b"); }
  void stored(String s, String t) { P.matcher(s); s = t; s.replace("a", "b"); }
  void inside(String s) { P.matcher(s.replace("a", "b")); P.matcher(s); Runnable r = () -> s.replace("a", "b"); }
}
