package nullarg;

import com.google.common.nullargstub.Guava;

/** An anonymous class: Error Prone reads the class's own constructor, which the engine does not model. */
public class Anonymous {
  void anonymous() {
    new Guava.Nested(null) {};
  }
}
