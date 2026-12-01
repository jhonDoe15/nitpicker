package p;

import java.io.File;
import java.util.ArrayDeque;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedList;
import java.util.List;
import java.util.Map;
import java.util.Set;

public class F {
  public void f1() { Set<String> s = new HashSet<>(); s.add("a"); for (String e : s) new File(e); }
  public void f2() { ArrayDeque<String> d = new ArrayDeque<>(); d.add("a"); for (String e : d) new File(e); }
  public void f3() { LinkedList<String> l = new LinkedList<>(); l.add("a"); for (String e : l) new File(e); }
  public void f4() { Map<String, String> m = new HashMap<>(); m.put("a", "b"); for (String e : m.keySet()) new File(e); }
  public void f5() { for (String e : List.of("a")) new File(e); }
  public void f6(String s) { Set<String> t = new HashSet<>(); t.add(s); for (String e : t) new File(e); }
}
