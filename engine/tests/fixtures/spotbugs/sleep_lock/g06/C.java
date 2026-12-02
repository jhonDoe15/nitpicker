package g06;
class C {
 void a() {
  synchronized (this) {
   run(() -> {
    try {
     Thread.sleep(10);
    } catch (InterruptedException e) {
     throw new IllegalStateException(e);
    }
   });
   run(new Runnable() {
    public void run() {
     try {
      Thread.sleep(10);
     } catch (InterruptedException e) {
      throw new IllegalStateException(e);
     }
    }
   });
  }
 }
 synchronized void b() {
  run(() -> {
   try {
    Thread.sleep(10);
   } catch (InterruptedException e) {
    throw new IllegalStateException(e);
   }
  });
 }
 static void run(Runnable r) {
  r.run();
 }
}
