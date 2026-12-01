package g09;
class C {
 synchronized void a() throws Exception {
  b();
 }
 void b() throws Exception {
  Thread.sleep(10);
 }
}
