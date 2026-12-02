package g03;
class C {
 final Object lock = new Object();
 void a1() throws InterruptedException {
  synchronized (lock) {
   while (!Thread.interrupted()) { wait(); }
  }
 }
}
