import com.google.errorprone.annotations.*;
import java.util.*;
public class C02 {
  class In<@ImmutableTypeParameter T> { }
  static class SIn<@ImmutableTypeParameter T> { static class Deeper<@ImmutableTypeParameter U> { } }
  void m(C02 o) { new C02().new In<List<String>>(); }
}
