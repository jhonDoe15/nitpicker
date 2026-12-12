package u;
import java.util.*;
import lib6.Nested;
class Nests {
  void m() {
    Object a = Nested.nested(null);
    Object b = Nested.fresh();
    List<?> c = Nested.fresh();
    Nested.fresh();
    var d = Nested.both();
    Object e = Nested.both();
  }
}
