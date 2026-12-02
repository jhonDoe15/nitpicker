package g07;
import java.util.Hashtable;
import java.util.Vector;
import java.util.Collections;
import java.util.List;
class C {
 private final Vector<String> vector = new Vector<>();
 private final Hashtable<String, String> table = new Hashtable<>();
 private final List<String> wrapped = Collections.synchronizedList(new java.util.ArrayList<>());
 void start() {
  new Thread(() -> {
   vector.add("a");
   if (!vector.contains("b")) {
    vector.add("b");
   }
   table.put("a", "b");
   if (table.get("c") == null) {
    table.put("c", "d");
   }
   if (!wrapped.contains("x")) {
    wrapped.add("x");
   }
  }).start();
 }
 void other() {
  if (!vector.contains("b")) {
   vector.add("b");
  }
  if (table.get("c") == null) {
   table.put("c", "d");
  }
  if (wrapped.isEmpty()) {
   wrapped.add("x");
  }
 }
}
