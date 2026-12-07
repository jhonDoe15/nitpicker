package app;
import java.util.Iterator;
public class PlainIt2 implements Iterator<String> {
  private final String[] items = {"a"}; private int i;
  public boolean hasNext() { return i < items.length; }
  public String next() { return items[i++]; }
}
