package u;
import lib6.Spec;
abstract class Routes extends Spec<Routes, Integer> {
  static abstract class Leaf extends Spec<Leaf, Long> {}
  void m(Leaf leaf) {
    Leaf a = route(leaf, x -> {});
    route(null, x -> {});
    Object b = route(null, null);
    var c = this.route(leaf, null);
  }
}
