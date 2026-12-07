package app;
import java.util.HashMap;
import lib.Bag;
public class N6 {
  public int viaBag(Bag bag) { int n = 0; for (String k : bag.keySet()) { n += bag.get(k).length(); } return n; }
  public int viaMap(HashMap<String, String> bag) { int n = 0; for (String k : bag.keySet()) { n += bag.get(k).length(); } return n; }
}
