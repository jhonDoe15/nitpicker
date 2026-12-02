package g07;
class C {
 void a() {
  run(() -> {
   synchronized (this) {
    try {
     Thread.sleep(10);
    } catch (InterruptedException e) {
     throw new IllegalStateException(e);
    }
   }
  });
 }
 static void run(Runnable r) {
  r.run();
 }
}
