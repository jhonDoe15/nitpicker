package p;

class E1Lambda {
  java.util.function.Supplier<Thing> s = () -> Thing.newBuilder().a(1).a(2).a(3).a(4).a(5).a(6).a(7).a(8).build();
}
