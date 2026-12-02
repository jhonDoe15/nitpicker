package g14;
class C {
 void a(Object o) throws Exception {
  synchronized (this) {
   synchronized (o) {
    Thread.sleep(20);
   }
  }
 }
 void b(boolean f) throws Exception {
  for (int i = 0; i < 3; i++) {
   synchronized (this) {
    try {
     f = !f;
    } finally {
     Thread.sleep(5);
    }
   }
  }
 }
 void c() throws Exception {
  synchronized (this) {
   Thread.sleep(1);
  }
  synchronized (this) {
   Thread.sleep(2);
  }
 }
}
