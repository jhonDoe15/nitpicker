import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedList;
import java.util.TreeMap;

class Calls {
  void m(
      ArrayList<String> as,
      ArrayList<StringBuilder> ab,
      LinkedList<Object> lo,
      Util.Box<StringBuilder> bb,
      Util.StrBox sb,
      Util.Pair<String, StringBuilder> p,
      Util.Pair<StringBuilder, String> q,
      HashSet<StringBuilder> hs,
      TreeMap<StringBuilder, Integer> tm) {
    Util.list(as);
    Util.list(ab);
    Util.list(lo);
    Util.list(bb);
    Util.list(sb);
    Util.map(p);
    Util.map(q);
    Util.coll(hs);
    Util.iter(ab);
    Util.iter(as);
    Util.map(tm);
    Util.first(ab).append("x");
    Util.coll(new ArrayList<StringBuilder>());
    Util.<StringBuilder>list(ab);
    Util.coll(bb);
  }
}
