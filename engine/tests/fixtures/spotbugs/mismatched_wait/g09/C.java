package g09;
class C {
 final Object lock = new Object();
 Object plain = new Object();
 static final Object SL = new Object();
 Object[] arr = new Object[1];
 void foo() {
 }
 Object get() {
  return lock;
 }
 void s1() throws InterruptedException {
  synchronized (get()) {
   while (!Thread.interrupted()) { get().wait(); }
  }
 }
 void s2() throws InterruptedException {
  synchronized (lock) {
   foo();
   while (!Thread.interrupted()) { lock.wait(); }
  }
 }
 void s3() throws InterruptedException {
  synchronized (plain) {
   plain = new Object();
   while (!Thread.interrupted()) { plain.wait(); }
  }
 }
 void s4() throws InterruptedException {
  synchronized (arr[0]) {
   while (!Thread.interrupted()) { arr[0].wait(); }
  }
 }
 void s5(C o) throws InterruptedException {
  synchronized (o.lock) {
   while (!Thread.interrupted()) { o.lock.wait(); }
  }
 }
 void s6(Object a) throws InterruptedException {
  synchronized ((Object) a) {
   while (!Thread.interrupted()) { a.wait(); }
  }
 }
 void s7() throws InterruptedException {
  synchronized (SL) {
   foo();
   while (!Thread.interrupted()) { SL.wait(); }
  }
 }
}
