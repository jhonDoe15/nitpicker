package q;
public class Widget {
  public static Builder builder() { return new Builder(); }
  public static class Builder {
    public Builder a(int x) { return this; }
    public Widget build() { return new Widget(); }
    public Widget buildX() { return new Widget(); }
  }
  public static class Deep { public static class Builder { public Builder a(int x){return this;} public Widget build(){return null;} } }
  public static <T> Gb<T> gb() { return new Gb<>(); }
  public static class Gb<T> { public Gb<T> a(int x){return this;} public Widget build(){return null;} }
}
