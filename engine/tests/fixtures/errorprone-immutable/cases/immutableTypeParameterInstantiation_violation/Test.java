class Test {
  A<Object> g() {
    // BUG: Diagnostic contains: instantiation of 'T' is mutable, 'Object' is mutable
    return new A<>();
  }
}
