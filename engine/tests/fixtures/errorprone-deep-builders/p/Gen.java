package p;

public class Gen<K, V> {
  public static <K, V> Builder<K, V> builder() { return new Builder<>(); }
  public static final class Builder<K, V> {
    public Builder<K, V> put(K k, V v) { return this; }
    public Gen<K, V> build() { return new Gen<>(); }
  }
}
