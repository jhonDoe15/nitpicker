class Cache {
  private final Object lock = new Object();
  private Object res;
  private Object open;

  void read() {
    synchronized (lock) {
      fill();
      reopen();
    }
  }

  private void fill() {
    fillSlow();
  }

  private void fillSlow() {
    res = new Object();
  }

  void reopen() {
    reopenSlow();
  }

  private void reopenSlow() {
    open = new Object();
  }

  private void loop() {
    loop();
    res = null;
  }

  private Object shared;

  void locked() {
    synchronized (lock) {
      viaLocked();
      shared = null;
    }
  }

  public void unlocked() {
    viaUnlocked();
  }

  private void viaLocked() {
    sharedHelper();
  }

  private void viaUnlocked() {
    sharedHelper();
  }

  private void sharedHelper() {
    shared = new Object();
  }

  void close() {
    synchronized (lock) {
      res = null;
      open = null;
    }
  }
}
