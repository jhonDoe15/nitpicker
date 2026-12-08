package appm;

import org.jspecify.annotations.Nullable;

public class LambdaExplicit {
  String field = "";
  @Nullable String nfield;

  <T> void m(String p, @Nullable String np, @Nullable String[] arr, String @Nullable [] arr2, Object o, T t) {
    java.util.function.Predicate<String> q = (String s) -> s == null;
  }

  String own() {
    return "";
  }

  @Nullable String ownNullable() {
    return null;
  }
}
