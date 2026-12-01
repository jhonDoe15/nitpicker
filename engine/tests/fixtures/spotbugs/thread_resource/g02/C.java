package g02;
import java.util.HashMap;
import java.util.Map;
class C extends Thread {
 private final Map<String, String> map = new HashMap<>();
 private StringBuilder text = new StringBuilder();
 public void run() {
  map.put("a", "b");
  text.append("t");
 }
 void other() {
  map.clear();
  text.setLength(0);
 }
}
class D implements Runnable {
 private final Map<String, String> map = new HashMap<>();
 public void run() {
  map.put("a", "b");
 }
 String get(String key) {
  return map.get(key);
 }
}
