package lib3;
public class Holder<U> {
  private Box<? super U> secret;
  private <V> Box<? super V> peek(Box<? super V> b) { return b; }
  public void open() {}
}
