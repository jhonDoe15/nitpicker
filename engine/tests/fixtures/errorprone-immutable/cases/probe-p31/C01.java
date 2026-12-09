import com.google.errorprone.annotations.*;
import java.util.*;
public class C01 {
  class In<@ImmutableTypeParameter T> { }
  static class SIn<@ImmutableTypeParameter T> { static class Deeper<@ImmutableTypeParameter U> { } }
  void m(C01 o) { this.new In<List<String>>(); }
}
