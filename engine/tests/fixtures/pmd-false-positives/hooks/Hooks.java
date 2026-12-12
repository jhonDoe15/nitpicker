public abstract class Hooks {
  public void onRenamed(Object order, String oldName, String newName) {
  }
  protected boolean retainTopic(String topic, boolean internal) {
    return true;
  }
  protected Object lookup(String key) {
    return null;
  }
  public void unsupported(String key) {
    throw new UnsupportedOperationException();
  }
  protected int missing(String key) {
    return -1;
  }
  static final int NONE = 0;
  protected int code(String key) {
    return NONE;
  }
  private void helper(int value) {
  }
  public static int first(int a, int b) {
    return a;
  }
  public final void sealed(int x) {
  }
  public int real(int a, int b) {
    int c = a * 2;
    return c;
  }
}
final class Closed {
  public void hook(int x) {
  }
}
