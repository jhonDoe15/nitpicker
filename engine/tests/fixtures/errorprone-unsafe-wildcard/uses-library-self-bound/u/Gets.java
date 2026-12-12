package u;
import lib6.Prov;
class Gets {
  void m() {
    Impl a = Prov.get(Impl.class);
    Object b = Prov.get(null);
    Prov.get(null);
    Impl c = Prov.any();
    Object d = Prov.any();
    Prov<?, ?> e = Prov.any();
    Runnable r = () -> Prov.get(null);
    var f = Prov.any();
    Impl g = Prov.<Impl, Integer>get(null);
    Object h = true ? Prov.any() : null;
  }
}
