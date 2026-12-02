package g05;
class C {
 final Object lock = new Object();
 void a(Object o) throws InterruptedException {
  synchronized (lock) {
   while (!Thread.interrupted()) { o.wait(5); }
   while (!Thread.interrupted()) { o.wait(5, 1); }
   o.notify();
   o.notifyAll();
   while (!Thread.interrupted()) { o.wait(); }
  }
 }
}
