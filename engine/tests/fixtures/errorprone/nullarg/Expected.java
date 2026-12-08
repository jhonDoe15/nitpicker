package nullarg;

import static nullarg.Asserts.assertThrows;

import com.google.common.nullargstub.Guava;

/** Calls that are expected to throw: Error Prone stays quiet there. */
public class Expected {
  void assertNpe() {
    assertThrows(NullPointerException.class, () -> Guava.take(null));
  }

  void assertSuper() {
    assertThrows(Exception.class, () -> Guava.take(null));
  }

  void assertOther() {
    assertThrows(IllegalStateException.class, () -> Guava.take(null));
  }

  void assertNoType() {
    assertThrows(() -> Guava.take(null));
  }

  void assertTheCall() {
    assertThrows(NullPointerException.class, () -> {});
    Asserts.assertThrows(NullPointerException.class, () -> {
      Guava.take(null);
    });
  }

  void assertInsideClass() {
    assertThrows(NullPointerException.class, new Runnable() {
      @Override
      public void run() {
        Guava.take(null);
      }
    });
  }

  void tryNpe() {
    try {
      Guava.take(null);
    } catch (NullPointerException e) {
      // expected
    }
  }

  void tryRuntime() {
    try {
      Guava.take(null);
    } catch (RuntimeException e) {
      // expected
    }
  }

  void tryOther() {
    try {
      Guava.take(null);
    } catch (IllegalStateException e) {
      // not expected
    }
  }

  void tryFinally() {
    try {
      Guava.take(null);
    } finally {
      // nothing
    }
  }

  void inCatch() {
    try {
      // nothing
    } catch (NullPointerException e) {
      Guava.take(null);
    }
  }

  void inFinally() {
    try {
      // nothing
    } catch (NullPointerException e) {
      // nothing
    } finally {
      Guava.take(null);
    }
  }

  void lambdaInTry() {
    try {
      Runnable r = () -> Guava.take(null);
    } catch (NullPointerException e) {
      // expected
    }
  }

  void classInTry() {
    try {
      new Object() {
        void run() {
          Guava.take(null);
        }
      };
    } catch (NullPointerException e) {
      // does not reach into the class
    }
  }

  void nestedTry() {
    try {
      try {
        Guava.take(null);
      } catch (IllegalStateException e) {
        // not expected
      }
    } catch (NullPointerException e) {
      // outer expected: the inner try's block is not the previous element
    }
  }

  void throwable() {
    try {
      Guava.take(null);
    } catch (Throwable e) {
      // expected
    }
  }
}
