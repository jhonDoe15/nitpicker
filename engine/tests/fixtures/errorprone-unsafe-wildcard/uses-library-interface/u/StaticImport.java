package u;
import static lib3.Prov.make;
import java.util.*;
class StaticImport {
  <U> void m() {
    Object o = make(null);
    List<String> l = Collections.singletonList(null);
  }
}
