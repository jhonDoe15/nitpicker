package p;

import java.io.Closeable;
import java.io.IOException;

class Joined {
  boolean same(Item left, Item right, boolean loud, Closeable held) {
    try (Closeable open = held) {
      if (loud) {
        left.hashCode();
        boom();
      }
    } catch (IOException e) {
      return left == right;
    }
    return false;
  }

  void boom() throws IOException {}
}
