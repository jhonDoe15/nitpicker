package g03;
class C {
 final Object lock = new Object();
 void a() throws Exception {
  synchronized (this) {
   Thread.sleep(10);
  }
 }
 void b() throws Exception {
  synchronized (lock) {
   Thread.sleep(10);
  }
 }
}
