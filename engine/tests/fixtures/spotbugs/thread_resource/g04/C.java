package g04;
import java.util.HashMap;
import java.util.Map;
class C {
 private static final Map<String, String> SHARED = new HashMap<>();
 private Map<String, String> loose = new HashMap<>();
 private final Object lock = new Object();
 void start() {
  new Thread(() -> SHARED.put("a", "b")).start();
  new Thread(() -> {
   synchronized (lock) {
    loose.put("a", "b");
   }
  }).start();
 }
 void use() {
  SHARED.clear();
  synchronized (lock) {
   loose.clear();
  }
 }
}
