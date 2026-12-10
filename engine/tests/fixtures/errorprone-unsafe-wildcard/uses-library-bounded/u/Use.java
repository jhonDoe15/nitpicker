package u;

import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import lib4.Feed;
import lib4.Gen;
import lib4.Holder;
import lib4.Leaf;
import lib4.Make;
import lib4.Obs;
import lib4.Sorted;
import lib4.Stat;
import lib4.Uses;

class Use<Q extends Enum<Q>, Z extends Leaf> {
  enum Color { RED }

  Holder<Color> h = new Holder<>();
  Stat<?> any;
  Obs<?> loose;

  void m(Stat<Color> s, Stat<?> w, Stat<? extends Color> e, Holder<Q> hq, Sorted<String> so, Uses<Leaf, Leaf> us) {
    s.add(null);
    w.add(null);
    e.add(null);
    hq.add(null);
    s.put(null);
    w.put(null);
    hq.with(null, null);
    new Holder<Color>().with(null, Color.RED);
    Holder.of(Color.RED);
    var x = Holder.of(Color.RED);
    Obs<?> y = s.get();
    Make<Color> mk = c -> null;
    Make<Q> mq = c -> null;
    Make<Color> block = c -> { return null; };
    Make<Color> ref = Holder::of;
    Object t = true ? null : s.get();
    Object t2 = true ? w.get() : null;
    us.pickSame(null);
    Uses.pick(null);
    Gen<?> g = us.sub;
    Gen<?> g2 = us.leaf;
    so.order();
    so.fallback();
    s.all().add(null);
    w.all().add(null);
    Collections.singletonList(s.get());
    Arrays.asList(s.get(), hq.get());
    List<?> l = Arrays.asList(w.get(), s.take());
    Feed.feed(null, null);
    Feed.obs(null, null);
    Feed.obs(null, Color.RED);
    Feed.<Color>obs(null, null);
    Make<Color> made = Feed.maker();
    hq.field = null;
    h.new Inner().inner = null;
    Obs<?> paren = (s.get());
    Obs<?> cast = (Obs<?>) null;
  }

  Make<Q> back() {
    return c -> null;
  }
}
