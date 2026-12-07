package app;

public record RecordCompactNonNull(String a, @lib.d.NonNull String b) {
  public RecordCompactNonNull {
    if (b == null) {}
  }
}
