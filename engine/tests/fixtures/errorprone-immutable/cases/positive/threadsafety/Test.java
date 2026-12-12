package threadsafety;

class Test extends Super {
  // BUG: Diagnostic contains: Class extends @Immutable type threadsafety.Super, but is not
  // immutable: 'Test' has non-final field 'x'
  public int x = 0;
}
