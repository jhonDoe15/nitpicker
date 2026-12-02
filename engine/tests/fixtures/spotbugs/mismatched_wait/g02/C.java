package g02;
class C {
 final Object lock = new Object();
 void a1(Object other) throws InterruptedException {
  synchronized (lock) {
   while (!Thread.interrupted()) { other.wait(); }
  }
 }
}
