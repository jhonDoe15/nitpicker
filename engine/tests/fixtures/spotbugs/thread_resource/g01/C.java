package g01;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
class C {
 private final Map<String, String> map = new HashMap<>();
 private final List<String> list = new ArrayList<>();
 private final StringBuilder text = new StringBuilder();
 private final ExecutorService pool = Executors.newFixedThreadPool(2);
 void start() {
  new Thread(() -> map.put("a", "b")).start();
  new Thread(new Runnable() {
   public void run() {
    list.add("x");
   }
  }).start();
  pool.execute(() -> text.append("t"));
  pool.execute(() -> map.clear());
 }
 int size() {
  return map.size() + list.size() + text.length();
 }
}
