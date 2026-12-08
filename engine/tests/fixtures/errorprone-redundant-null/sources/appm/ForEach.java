package appm;

import org.jspecify.annotations.Nullable;

public class ForEach {
  String field = "";
  @Nullable String nfield;

  <T> void m(String p, @Nullable String np, @Nullable String[] arr, String @Nullable [] arr2, Object o, T t) {
    for (String s : new String[0]) {
      if (s == null) {}
    }
  }

  String own() {
    return "";
  }

  @Nullable String ownNullable() {
    return null;
  }
}
