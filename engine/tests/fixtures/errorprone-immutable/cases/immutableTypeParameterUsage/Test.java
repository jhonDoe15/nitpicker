import com.google.errorprone.annotations.ImmutableTypeParameter;

class T {
  static <@ImmutableTypeParameter T> void f() {}
}
