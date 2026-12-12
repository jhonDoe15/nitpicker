package p;
import java.util.*;
public class Gen3<T> {
  public Builder<T> toBuilder() { return new Builder<>(); }
  public static Builder<? extends Number> wn() { return new Builder<Integer>(); }
  public static Builder<? super Integer> ws() { return new Builder<Integer>(); }
  public static <T extends Comparable<T>> Builder<T> cmp() { return new Builder<>(); }
  public static <T> Builder<T> mk(T t) { return new Builder<>(); }
  public class In { public class Builder { public Builder a(int x){return this;} public Gen3<T> build(){return null;} } }
  public In in() { return new In(); }
  public interface IB { Builder b(); class Builder { public Builder a(int x){return this;} public Object build(){return null;} } }
  public enum En { X; public static class Builder { public Builder a(int x){return this;} public Object build(){return null;} } }
  public static class Builder<T> {
    public Builder<T> a(int x) { return this; }
    public Gen3<T> build() { return new Gen3<>(); }
    public Builder<T> self() { return this; }
    public <A extends Builder<T>> A me() { return null; }
    public static Builder<String> s() { return new Builder<>(); }
  }
}
