package g10;
class C {
 void a() throws Exception {
  synchronized (this) {
   Thread.currentThread().sleep(10);
   Thread t = Thread.currentThread();
   t.sleep(10);
  }
 }
}
