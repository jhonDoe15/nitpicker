package app;
import java.util.Iterator;
public class PlainIt3 implements Iterator<String> {
  private int i;
  public boolean hasNext() { return i < 3; }
  public String next() { i++; return null; }
}
