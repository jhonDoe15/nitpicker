import android.os.Binder;

class Identity {
  long saved;

  void restoredInline() {
    long id = Binder.clearCallingIdentity();
    work();
    Binder.restoreCallingIdentity(id);
  }

  void restoredInFinally() {
    long id = Binder.clearCallingIdentity();
    try {
      work();
    } finally {
      Binder.restoreCallingIdentity(id);
    }
  }

  void restoredInCatch() {
    long id = Binder.clearCallingIdentity();
    try {
      work();
    } catch (RuntimeException e) {
      Binder.restoreCallingIdentity(id);
    }
  }

  void restoredInTryBody() {
    long id = Binder.clearCallingIdentity();
    try {
      work();
      Binder.restoreCallingIdentity(id);
    } finally {
      work();
    }
  }

  void restoredInTryWithResources() throws Exception {
    long id = Binder.clearCallingIdentity();
    try (java.io.StringReader reader = new java.io.StringReader("")) {
      Binder.restoreCallingIdentity(id);
    }
  }

  void restoredInAnonymousClassInTry() {
    long id = Binder.clearCallingIdentity();
    try {
      new Runnable() {
        public void run() {
          Binder.restoreCallingIdentity(id);
        }
      }.run();
    } finally {
      work();
    }
  }

  void restoredInFieldAssignedIdentity() {
    saved = Binder.clearCallingIdentity();
    work();
    Binder.restoreCallingIdentity(saved);
  }

  void restoredUnderCondition(boolean restore) {
    long id = Binder.clearCallingIdentity();
    if (restore) {
      Binder.restoreCallingIdentity(id);
    }
  }

  void restoredInLambda() {
    long id = Binder.clearCallingIdentity();
    Runnable restore = () -> Binder.restoreCallingIdentity(id);
  }

  void restoredAfterTry() {
    long id = Binder.clearCallingIdentity();
    try {
      work();
    } catch (RuntimeException e) {
    }
    Binder.restoreCallingIdentity(id);
  }

  void restoredWithoutClear(long id) {
    Binder.restoreCallingIdentity(id);
  }

  void neverRestored() {
    long id = Binder.clearCallingIdentity();
    work();
  }

  void work() {}
}
