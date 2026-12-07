package app;
public class Sub extends lib.Base<String> {
  private String cur = "x"; private boolean more = true;
  public boolean hasNext() { return more; }
  public String next() { more = false; return cur; }
}
