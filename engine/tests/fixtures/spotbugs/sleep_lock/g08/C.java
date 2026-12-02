package g08;
import java.util.concurrent.TimeUnit;
class C {
 synchronized void a() throws Exception {
  TimeUnit.SECONDS.sleep(1);
 }
 synchronized void b() throws Exception {
  Thread.sleep(1, 5);
 }
 synchronized void c() throws Exception {
  Thread.sleep(1);
  Thread.sleep(2);
 }
}
