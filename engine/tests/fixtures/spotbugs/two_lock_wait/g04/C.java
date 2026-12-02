package g04;
class C {
 final Object a = new Object();
 final Object b = new Object();
 synchronized void w() throws InterruptedException {
  synchronized (a) {
   while (!Thread.interrupted()) { b.wait(); }
  }
 }
 synchronized void x() throws InterruptedException {
  synchronized (this) {
   while (!Thread.interrupted()) { wait(); }
  }
 }
 void n() {
  synchronized (a) {
   synchronized (b) {
    b.notify();
   }
  }
 }
}
