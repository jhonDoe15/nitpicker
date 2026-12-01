package g13;
class C {
 class In {
  synchronized void a() throws Exception {
   Thread.sleep(10);
  }
 }
 void b() throws Exception {
  synchronized (this) {
   class Local {
    void run() throws Exception {
     Thread.sleep(10);
    }
   }
  }
 }
}
