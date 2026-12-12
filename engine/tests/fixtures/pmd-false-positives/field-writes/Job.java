class Job {
  enum Status { RUNNING, DONE, FAILED }
  interface Worker { void work() throws Exception; }
  private volatile Status status;
  private int count;
  private Worker worker;
  void run() {
    status = Status.RUNNING;
    try {
      worker.work();
      status = Status.DONE;
    } catch (Exception e) {
      status = Status.FAILED;
    }
  }
  void plain() {
    count = 1;
    count = 2;
  }
  void sync() {
    count = 1;
    synchronized (this) { count = 3; }
  }
  int local() {
    int x = 1;
    x = 2;
    return x;
  }
  void lambda() {
    count = 5;
    Runnable r = () -> {};
    count = 6;
  }
  void after() {
    count = 7;
    count = 8;
    worker.toString();
  }
  void loop(int[] items) {
    for (int item : items) {
      count = item;
      worker.toString();
    }
  }
}
