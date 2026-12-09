package threadsafety;

class Test<U> extends Super<U> {
  // BUG: Diagnostic contains: mutable type for 'U'
  public final Test<Object> x = null;
}
