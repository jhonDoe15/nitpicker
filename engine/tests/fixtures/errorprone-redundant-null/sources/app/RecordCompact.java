package app;

public record RecordCompact(String a, @lib.d.NonNull String b) {
  public RecordCompact {
    if (a == null) {}
  }
}
