package app;

public class LibraryMissingAnnotationClassField {
  String field;
  @lib.d.NonNull String nnField;
  final String finalField = "x";

  <T> void m(String p, @lib.d.NonNull String nnp, lib.Api api, Object o, lib2.Gone gone, T t, T[] ts) {
    if (gone.field == null) {}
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
