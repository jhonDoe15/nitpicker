package nullarg;

import com.google.common.nullargstub.Guava;

/** A union in a catch: the engine leaves the file to Error Prone. */
public class Unions {
  void union() {
    try {
      Guava.take(null);
    } catch (IllegalStateException | NullPointerException e) {
      // expected
    }
  }

  void unionOther() {
    try {
      Guava.take(null);
    } catch (IllegalStateException | IllegalArgumentException e) {
      // not expected
    }
  }
}
