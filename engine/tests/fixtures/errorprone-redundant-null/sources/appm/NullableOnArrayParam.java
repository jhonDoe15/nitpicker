package appm;

import org.jspecify.annotations.Nullable;

public class NullableOnArrayParam {
  String field = "";
  @Nullable String nfield;

  <T> void m(String p, @Nullable String np, @Nullable String[] arr, String @Nullable [] arr2, Object o, T t) {
    if (arr2 == null) {}
  }

  String own() {
    return "";
  }

  @Nullable String ownNullable() {
    return null;
  }
}
