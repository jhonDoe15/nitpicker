package threadsafety;

class Test implements J {
  // BUG: Diagnostic contains: non-final field 'x'
  public int x = 0;
}
