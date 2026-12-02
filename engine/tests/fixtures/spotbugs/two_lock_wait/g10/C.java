package g10;
class C {
 final Object a = new Object();
 final Object b = new Object();
 C() {
  synchronized (a) {
   synchronized (b) {
    b.notify();
   }
  }
 }
 void l() {
  run(() -> {
   synchronized (a) {
    synchronized (b) {
     try {
      while (!Thread.interrupted()) { b.wait(); }
     } catch (InterruptedException e) {
      throw new IllegalStateException(e);
     }
    }
   }
  });
 }
 static void s(Object x, Object y) throws InterruptedException {
  synchronized (x) {
   synchronized (y) {
    while (!Thread.interrupted()) { y.wait(0, 1); }
   }
  }
 }
 static void run(Runnable r) {
  r.run();
 }
}
