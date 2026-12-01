// The local List keeps java.util.List from being shortened, so only the nullness annotation is under test.
public class S43RncScoped {
  static class List {}

  java.util.@org.jspecify.annotations.Nullable List<String> scopedNullable() {
    return null;
  }

  java.util.@org.jspecify.annotations.NonNull List<String> scopedNonNull() {
    return null;
  }

  java.util.List<String> scopedPlain() {
    return null;
  }

  List local() {
    return null;
  }
}
