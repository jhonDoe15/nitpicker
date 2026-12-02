package g07;
class C {
 final Object lock = new Object();
 static final Object SL = new Object();
 void foo() {
 }
 synchronized void e1(Object p) throws InterruptedException {
  synchronized (SL) {
   foo();
  }
  while (!Thread.interrupted()) { p.wait(); }
 }
 void e2(Object p) throws InterruptedException {
  synchronized (SL) {
   foo();
  }
  while (!Thread.interrupted()) { p.wait(); }
  p.notify();
 }
 void e3(Object p, boolean f) throws InterruptedException {
  if (f) {
   synchronized (lock) {
    foo();
   }
  } else {
   while (!Thread.interrupted()) { p.wait(); }
  }
  synchronized (lock) {
   while (!Thread.interrupted()) { (f ? p : lock).wait(); }
  }
 }
}
