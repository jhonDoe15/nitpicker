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

  void close() {
    synchronized (lock) {
      res = null;
      open = null;
    }
  }
}
