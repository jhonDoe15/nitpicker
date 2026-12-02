package g10;
class C {
 final Object lock = new Object();
 Object plain = new Object();
 static final Object SL = new Object();
 Object get() {
  return lock;
 }
 void d1() throws InterruptedException {
  synchronized (lock) {
   while (!Thread.interrupted()) { plain.wait(); }
  }
 }
 void d2(Object p) throws InterruptedException {
  synchronized (p) {
   while (!Thread.interrupted()) { lock.wait(); }
  }
 }
 void d3(Object p) throws InterruptedException {
  synchronized (p) {
   while (!Thread.interrupted()) { get().wait(); }
  }
 }
 void d4() throws InterruptedException {
  synchronized (lock) {
   Object x = new Object();
   while (!Thread.interrupted()) { x.wait(); }
  }
 }
 void d5() throws InterruptedException {
  synchronized (lock) {
   while (!Thread.interrupted()) { SL.wait(); }
  }
 }
 void d6(Object p1, Object p2) throws InterruptedException {
  synchronized (p1) {
   while (!Thread.interrupted()) { p2.wait(); }
  }
 }
 void d7(Object p) throws InterruptedException {
  synchronized (get()) {
   while (!Thread.interrupted()) { p.wait(); }
  }
 }
 void d8(Object p) throws InterruptedException {
  synchronized (this) {
   while (!Thread.interrupted()) { p.wait(); }
  }
 }
 void d9() throws InterruptedException {
  synchronized (this) {
   while (!Thread.interrupted()) { lock.wait(); }
  }
 }
}
