package g06;
class C {
 final Object a = new Object();
 final Object b = new Object();
 void w() throws InterruptedException {
  synchronized (a) {
   synchronized (b) {
    while (!Thread.interrupted()) { b.wait(); }
   }
  }
 }
 void l() {
  run(() -> {
   synchronized (a) {
    synchronized (b) {
     b.notify();
    }
   }
  });
 }
 static void run(Runnable r) {
  r.run();
 }
}
