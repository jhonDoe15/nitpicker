package g01;
class C {
 final Object lock = new Object();
 void a1() throws InterruptedException {
  synchronized (lock) {
   while (!Thread.interrupted()) { lock.wait(); }
  }
 }
 void a2() throws InterruptedException {
  synchronized (this.lock) {
   while (!Thread.interrupted()) { lock.wait(); }
   while (!Thread.interrupted()) { this.lock.wait(); }
  }
 }
 void a3() throws InterruptedException {
  synchronized (this) {
   while (!Thread.interrupted()) { wait(); }
   while (!Thread.interrupted()) { this.wait(); }
  }
 }
 synchronized void a4() throws InterruptedException {
  while (!Thread.interrupted()) { wait(); }
 }
 void a5(Object o) throws InterruptedException {
  synchronized (o) {
   synchronized (lock) {
    while (!Thread.interrupted()) { o.wait(); }
    while (!Thread.interrupted()) { lock.wait(); }
   }
  }
 }
}
