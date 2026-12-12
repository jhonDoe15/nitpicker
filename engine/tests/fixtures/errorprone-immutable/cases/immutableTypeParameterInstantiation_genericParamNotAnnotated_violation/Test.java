class Test {
  <T> A<T> k() {
    // BUG: Diagnostic contains: instantiation of 'T' is mutable, 'T' is a mutable type variable
    return new A<>();
  }
}
