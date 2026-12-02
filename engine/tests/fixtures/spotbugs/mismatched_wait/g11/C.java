package g11;
class C {
 final Object lock = new Object();
 void foo() {
 }
 synchronized void d1(Object p) throws InterruptedException {
  synchronized (lock) {
   while (!Thread.interrupted()) { p.wait(); }
  }
 }
 void d2(Object p, Object q) throws InterruptedException {
  synchronized (lock) {
   synchronized (q) {
    while (!Thread.interrupted()) { p.wait(); }
   }
  }
 }
 void d3(Object p) throws InterruptedException {
  synchronized (p) {
   synchronized (lock) {
    while (!Thread.interrupted()) { p.wait(); }
   }
  }
  synchronized (lock) {
   while (!Thread.interrupted()) { p.wait(); }
  }
 }
 void d4(Object p) throws InterruptedException {
  synchronized (lock) {
   foo();
   while (!Thread.interrupted()) { p.wait(); }
  }
 }
}
