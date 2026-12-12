package threadsafety;

class Test extends Super<Integer> {
  // BUG: Diagnostic contains: non-final
  public int x = 0;
}
