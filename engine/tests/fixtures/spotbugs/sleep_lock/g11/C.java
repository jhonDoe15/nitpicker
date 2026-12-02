package g11;
class C extends Thread {
 synchronized void a() throws Exception {
  sleep(10);
 }
 synchronized void b() throws Exception {
  C.sleep(10);
 }
 synchronized void c() throws Exception {
  Thread.sleep(10);
 }
}
