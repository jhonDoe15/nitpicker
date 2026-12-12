package u;
import lib6.*;
class Offs {
  Off<?> field;
  void m(Off<Marker> o) {
    boolean a = o.close(null);
    boolean b = o.close(Off.of());
    Object c = Off.of();
    RawOff.take(null);
    Object d = RawOff.of();
  }
}
