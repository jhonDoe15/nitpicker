package g09;
class C {
 static synchronized void w(Object o) throws InterruptedException {
  synchronized (o) {
   while (!Thread.interrupted()) { o.wait(); }
  }
 }
 static synchronized void n(Object o) {
  synchronized (o) {
   o.notify();
  }
 }
}
