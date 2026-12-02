package g12;
class C {
 final Object lock = new Object();
 C() throws Exception {
  synchronized (lock) {
   Thread.sleep(10);
  }
 }
 static {
  synchronized (C.class) {
   try {
    Thread.sleep(10);
   } catch (InterruptedException e) {
    throw new IllegalStateException(e);
   }
  }
 }
}
