package u;

import java.util.List;
import lib4.Holder;
import lib4.Obs;
import lib4.Stat;

class Written<Q extends Enum<Q>> {
  enum Color { RED }

  class Impl extends Holder<Color> {
    @Override
    public Obs<? super Color> get() {
      return null;
    }
  }

  class Impl2 implements Stat<Q> {
    public void add(Obs<? super Q> o) {}
    public Obs<? super Q> get() { return null; }
    public List<Obs<? super Q>> all() { return null; }
    public void put(Obs<? super Q> o) {}
    public Obs<? super Q> take() { return null; }
  }
}
