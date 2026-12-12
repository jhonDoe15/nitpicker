package p;

class F7LambdaIn {
  Thing f() {
    return Thing.newBuilder().a(1).a(2).s(((java.util.function.Supplier<String>) () -> String.valueOf(String.valueOf(String.valueOf(String.valueOf(1))))).get()).a(4).build();
  }
}
