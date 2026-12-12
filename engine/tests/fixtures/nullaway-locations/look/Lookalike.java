package look;

class Lookalike {
  @Nullable int notJSpecify;

  @SuppressWarnings("JSpecifyUnrecognizedAnnotationLocation")
  void suppressed() {
    @org.jspecify.annotations.Nullable int local = 0;
  }

  void reported() {
    @org.jspecify.annotations.NonNull int local = 0;
  }
}
