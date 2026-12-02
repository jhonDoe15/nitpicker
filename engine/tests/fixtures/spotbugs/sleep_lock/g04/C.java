package g04;
class C {
 void a() throws Exception {
  Thread.sleep(10);
 }
 void b() throws Exception {
  synchronized (this) {
   System.out.println();
  }
  Thread.sleep(10);
 }
 void c(boolean f) throws Exception {
  if (f) {
   synchronized (this) {
    f = false;
   }
  } else {
   Thread.sleep(10);
  }
 }
}
