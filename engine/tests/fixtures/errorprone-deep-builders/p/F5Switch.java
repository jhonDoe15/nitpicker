package p;

class F5Switch {
  Thing f(Thing t) {
    return t.toBuilder().a(1).a(2).a(3).a(4).a(5).a(6).a(7).a(8).build().toBuilder().a(9).build();
  }
}
