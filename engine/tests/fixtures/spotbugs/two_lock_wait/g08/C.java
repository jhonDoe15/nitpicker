package g08;
class C {
 final Object a = new Object();
 final Object b = new Object();
 final Object c = new Object();
 void q() throws InterruptedException {
  synchronized (a) {
   synchronized (b) {
    synchronized (c) {
     while (!Thread.interrupted()) { c.wait(); }
     while (!Thread.interrupted()) { c.wait(5); }
     while (!Thread.interrupted()) { c.wait(5, 1); }
    }
   }
  }
 }
 void r() throws InterruptedException {
  synchronized (a) {
   synchronized (b) {
    while (!Thread.interrupted()) { b.wait(); }
   }
   while (!Thread.interrupted()) { a.wait(); }
  }
 }
 void n() {
  synchronized (a) {
   synchronized (b) {
    synchronized (c) {
     a.notifyAll();
    }
   }
  }
 }
}
