package inlb;

import java.util.List;
import java.util.function.Supplier;
import inla.Api;

class Uses {
  int Helper = 3;

  void calls(Api api, List<String> xs, String[] arr) {
    api.stale();
    api.stale().stale();
    api.self();
    api.fresh().self();
    make().self();
    Api.old(1, 2 * 3);
    Object o = Api.old(1, 2);
    int t = Api.times(1 + 2, 3) * 4;
    int t2 = 4 - Api.times(1, 2);
    int t3 = Api.times(-1, 2) + 1;
    String t4 = Api.Nested.class.getName();
    String s = "" + Api.negate(2);
    int p = Api.pick(true, 1, 2) + 1;
    int p2 = Api.pick(true, 1, 2);
    api.all();
    api.all("a");
    api.all("a", "b");
    api.all(arr);
    Api.spread("x");
    Api.spread("x", "y", "z");
    Api.count(xs);
    double r = Api.root(4.0);
    api.legacy();
    new Api("x");
    Object made = new Api("y").stale();
    api.blank(/* why */);
    int w = Api.wrap(1 + 2) * 3;
    int b = Api.bump(1);
    Supplier<Api> f = api::stale;
    Supplier<Api> g = api::self;
    String n = new Api.Nested().name();
    if (Api.times(1, 2) > 0) {}
    boolean c = !(Api.pick(true, 1, 2) > 0);
    long l = (long) Api.times(1, 2);
    Integer boxed = (Integer) Api.negate(-1);
    Runnable run = () -> Api.times(1, 2);
    int[] all = {Api.times(1, 2)};
  }

  Api make() {
    return new Api();
  }
}
