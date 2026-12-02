package g05;
import java.util.HashMap;
import java.util.Map;
class C {
 private final Map<String, String> map = new HashMap<>();
 void start() {
  new Thread(() -> System.out.println(map)).start();
 }
 void read() {
  System.out.println(map);
 }
 void local() {
  Map<String, String> mine = new HashMap<>();
  new Thread(() -> mine.put("a", "b")).start();
  mine.clear();
 }
}
