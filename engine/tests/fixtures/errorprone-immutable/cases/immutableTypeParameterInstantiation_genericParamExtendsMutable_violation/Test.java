class Test {
  <T extends MyMutableType> A<T> i() {
    // BUG: Diagnostic contains: instantiation of 'T' is mutable, 'T' is a mutable type variable
    return new A<>();
  }
}
