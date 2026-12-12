class Test {
  public Object method() {
    // BUG: Diagnostic contains: instantiation of 'T' is mutable, the declaration of
    // type 'MutableClass' is not annotated with
    // @com.google.errorprone.annotations.Immutable
    return new GenericWithImmutableParam<MutableClass>();
  }
}
