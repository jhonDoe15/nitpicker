package g12;
class C {
 static final Object SL = new Object();
 static synchronized void e1(Object p) throws InterruptedException {
  synchronized (SL) {
   System.out.println();
  }
  while (!Thread.interrupted()) { p.wait(); }
  while (!Thread.interrupted()) { C.class.wait(); }
 }
 static synchronized void e2(Object p) throws InterruptedException {
  synchronized (SL) {
   while (!Thread.interrupted()) { C.class.wait(); }
   while (!Thread.interrupted()) { p.wait(); }
  }
 }
 static synchronized void e3() throws InterruptedException {
  while (!Thread.interrupted()) { C.class.wait(); }
  while (!Thread.interrupted()) { Object.class.wait(); }
 }
 static void e4() throws InterruptedException {
  synchronized (C.class) {
   while (!Thread.interrupted()) { C.class.wait(); }
  }
 }
}
