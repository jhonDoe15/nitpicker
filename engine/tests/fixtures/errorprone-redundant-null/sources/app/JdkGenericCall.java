package app;

public class JdkGenericCall {
  String field;
  @lib.d.NonNull String nnField;
  final String finalField = "x";

  <T> void m(String p, @lib.d.NonNull String nnp, lib.Api api, Object o, lib2.Gone gone, T t, T[] ts) {
    String s = java.util.stream.Stream.of("a").reduce(null, (a, b) -> b);
    if (s == null) {}
  }

  String own() {
    return null;
  }

  @lib.d.NonNull String ownNonNull() {
    return "";
  }

  <T> T ownGeneric() {
    return null;
  }
}
