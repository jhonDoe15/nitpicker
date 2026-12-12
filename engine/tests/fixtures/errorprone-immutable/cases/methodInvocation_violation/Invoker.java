class Invoker {
  public void method() {
    // BUG: Diagnostic contains: instantiation of 'T' is mutable, the declaration of type
    // 'MutableClass' is not annotated with @com.google.errorprone.annotations.Immutable
    new Clazz().method(78, new MutableClass());
  }
}
