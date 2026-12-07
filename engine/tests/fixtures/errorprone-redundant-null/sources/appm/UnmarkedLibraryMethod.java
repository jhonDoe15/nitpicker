package appm;

import org.jspecify.annotations.Nullable;

public class UnmarkedLibraryMethod {
  String field = "";
  @Nullable String nfield;

  <T> void m(String p, @Nullable String np, @Nullable String[] arr, String @Nullable [] arr2, Object o, T t) {
    if (new lib.Api().plain() == null) {}
  }

  String own() {
    return "";
  }

  @Nullable String ownNullable() {
    return null;
  }
}
