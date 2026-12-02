package g10;
import java.util.Collections;
import java.util.HashMap;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
class C extends Thread {
 private final StringBuffer buffer = new StringBuffer();
 private final Map<String, String> sync = Collections.synchronizedMap(new HashMap<>());
 private final ExecutorService pool = Executors.newCachedThreadPool();
 public void run() {
  buffer.append("a").append("b").append("c");
  sync.put("a", sync.get("b"));
  Runnable r = () -> buffer.append("x").append(buffer.length());
  pool.execute(r);
  pool.execute(r);
  new Thread(r).start();
 }
 static void shared(StringBuffer sb) {
  Runnable r = () -> sb.append("a").append("b");
  new Thread(r).start();
  new Thread(r).start();
  sb.append("c").append("d");
 }
}
