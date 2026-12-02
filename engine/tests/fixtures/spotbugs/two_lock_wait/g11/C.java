package g11;
class C {
 final Object a = new Object();
 final Object b = new Object();
 void w() throws InterruptedException {
  synchronized (a) {
   synchronized (b) {
    System.out.println();
   }
   while (!Thread.interrupted()) { a.wait(); }
  }
 }
 void x() throws InterruptedException {
  synchronized (a) {
   run(() -> {
    synchronized (b) {
     try {
      while (!Thread.interrupted()) { b.wait(); }
     } catch (InterruptedException e) {
      throw new IllegalStateException(e);
     }
    }
   });
  }
 }
 void n() {
  synchronized (a) {
   synchronized (b) {
    b.notify();
   }
  }
 }
 static void run(Runnable r) {
  r.run();
 }
}
