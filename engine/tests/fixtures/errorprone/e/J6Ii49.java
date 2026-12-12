public final class J6Ii49 {
  public void doTest() {
    J6Ii48 client = new J6Ii48();
    client.before(1);
    client.before();
    client.before(1, 2, 3);
    client.extraBefore(42, 1);
    client.extraBefore(42);
    client.extraBefore(42, 1, 2, 3);
    client.ignoreVarargs(42, 1);
    client.ignoreVarargs(42);
    client.ignoreVarargs(42, 1, 2, 3);
  }
}
