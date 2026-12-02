package g03;
import java.util.HashMap;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.atomic.AtomicInteger;
class C {
 private final Map<String, String> safe = new ConcurrentHashMap<>();
 private final CopyOnWriteArrayList<String> copy = new CopyOnWriteArrayList<>();
 private final AtomicInteger count = new AtomicInteger();
 private final Map<String, String> plain = new HashMap<>();
 void start() {
  new Thread(() -> {
   safe.put("a", "b");
   copy.add("c");
   count.incrementAndGet();
  }).start();
 }
 void use() {
  safe.clear();
  copy.clear();
  count.set(0);
 }
 synchronized void guarded() {
  plain.clear();
 }
}
