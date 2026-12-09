import com.google.errorprone.annotations.*;
import java.util.*;
public class C00 {
  class In<@ImmutableTypeParameter T> { }
  static class SIn<@ImmutableTypeParameter T> { static class Deeper<@ImmutableTypeParameter U> { } }
  void m(C00 o) { o.new In<List<String>>(); }
}
