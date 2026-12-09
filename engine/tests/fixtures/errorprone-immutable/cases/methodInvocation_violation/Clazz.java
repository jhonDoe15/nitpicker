import com.google.errorprone.annotations.ImmutableTypeParameter;

class Clazz {
  public <@ImmutableTypeParameter T> void method(int m, T v) {}
}
