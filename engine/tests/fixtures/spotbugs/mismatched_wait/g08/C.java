package g08;
class C {
 final Object lock = new Object();
 void f1() throws InterruptedException {
  Object l = lock;
  synchronized (lock) {
   while (!Thread.interrupted()) { l.wait(); }
  }
 }
 void f2(Object p) throws InterruptedException {
  Object l = p;
  synchronized (l) {
   while (!Thread.interrupted()) { p.wait(); }
  }
 }
 void f3() throws InterruptedException {
  synchronized (lock) {
   Object l = lock;
   while (!Thread.interrupted()) { l.wait(); }
  }
 }
 void f4(Object other) throws InterruptedException {
  Object l = lock;
  l = other;
  synchronized (lock) {
   while (!Thread.interrupted()) { l.wait(); }
  }
 }
 void f5() throws InterruptedException {
  synchronized (lock) {
   while (!Thread.interrupted()) { (lock).wait(); }
   while (!Thread.interrupted()) { ((Object) lock).wait(); }
  }
 }
}
