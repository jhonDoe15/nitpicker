package app;
import java.util.Iterator;
public class PlainIt implements Iterator<String> {
  private String cur = "x"; private boolean more = true;
  public boolean hasNext() { return more; }
  public String next() { more = false; return cur; }
}
