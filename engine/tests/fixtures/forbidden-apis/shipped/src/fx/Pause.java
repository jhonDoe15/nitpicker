package fx;
import java.util.concurrent.TimeUnit;
public class Pause {
  void a() throws Exception { Thread.sleep(1); }
  void b() throws Exception { Thread.sleep(1, 5); }
  void c() throws Exception { Thread.sleep(java.time.Duration.ofMillis(1)); }
  void d() throws Exception { TimeUnit.SECONDS.sleep(1); }
  void e() throws Exception { MyThread.sleep(1); }
  static class MyThread extends Thread {
    @Override public void run() { start(); this.start(); }
    void g() { Thread.currentThread().start(); }
  }
  void exec() throws Exception {
    Runtime.getRuntime().exec("ls");
    Runtime.getRuntime().exec("ls", null);
    Runtime.getRuntime().exec("ls", null, null);
    Runtime.getRuntime().exec(new String[] {"ls"});
  }
  void ois(java.io.InputStream in) throws Exception {
    new java.io.ObjectInputStream(in);
    new java.io.ObjectOutputStream(System.out);
  }
  static class MyOis extends java.io.ObjectInputStream { MyOis(java.io.InputStream in) throws java.io.IOException { super(in); } }
  void threads(Runnable r) {
    new Thread(r).start();
    Thread.ofVirtual().start(r);
    Thread.startVirtualThread(r);
    Thread.ofPlatform().start(r);
    Thread.Builder b = Thread.ofVirtual();
    b.start(r);
    java.lang.invoke.MethodHandle mh = null;
    try { mh.invokeExact(1); mh.invoke("x"); } catch (Throwable t) {}
  }
}
