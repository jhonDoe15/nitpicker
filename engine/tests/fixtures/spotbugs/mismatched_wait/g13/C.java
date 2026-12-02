package g13;
class C {
 final Object lock = new Object();
 static final Object SL = new Object();
 void e1(Object p) {
  synchronized (lock) {
   run(() -> {
    synchronized (SL) {
     try {
      while (!Thread.interrupted()) { p.wait(); }
     } catch (InterruptedException e) {
      throw new IllegalStateException(e);
     }
    }
   });
  }
 }
 void e2(Object p) {
  synchronized (lock) {
   run(() -> {
    try {
     while (!Thread.interrupted()) { p.wait(); }
    } catch (InterruptedException e) {
     throw new IllegalStateException(e);
    }
   });
   run(new Runnable() {
    public void run() {
     try {
      while (!Thread.interrupted()) { p.wait(); }
     } catch (InterruptedException e) {
      throw new IllegalStateException(e);
     }
    }
   });
  }
 }
 static void run(Runnable r) {
  r.run();
 }
}
