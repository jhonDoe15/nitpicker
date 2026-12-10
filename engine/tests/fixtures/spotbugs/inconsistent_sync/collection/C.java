package collection;
import java.util.*;
public class C {
  private List<Object> f = new ArrayList<>();
  public synchronized void a(Object o) { f.add(o); }
  public synchronized int b() { return f.size(); }
  public void c(Object o) { f.add(o); }
  public void d() { f = new ArrayList<>(); }
}
