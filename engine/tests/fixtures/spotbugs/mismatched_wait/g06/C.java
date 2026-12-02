package g06;
class C {
 final Object lock = new Object();
 Object get() {
  return lock;
 }
 void b1(Object other) throws InterruptedException {
  while (!Thread.interrupted()) { other.wait(); }
  other.notify();
 }
 synchronized void b2(Object other) throws InterruptedException {
  while (!Thread.interrupted()) { other.wait(); }
  other.notify();
 }
 void b3() throws InterruptedException {
  run(() -> {
   try {
    while (!Thread.interrupted()) { get().wait(); }
   } catch (InterruptedException e) {
    throw new IllegalStateException(e);
   }
  });
 }
 static void run(Runnable r) {
  r.run();
 }
}
