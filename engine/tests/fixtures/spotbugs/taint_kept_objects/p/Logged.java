package p;

import java.sql.Statement;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.logging.Level;
import java.util.logging.Logger;

class Logged {
  static final Logger LOG = Logger.getLogger("x");

  static native void many(Object... values);

  static native void first(Object value, Object... values);

  void builder(Statement statement) throws Exception {
    StringBuilder query = new StringBuilder("select 1");
    query.append(" from t");
    LOG.log(Level.INFO, "{0}", query);
    statement.execute(query.toString());
  }

  void array(Statement statement) throws Exception {
    StringBuilder query = new StringBuilder("select 1");
    LOG.log(Level.INFO, "{0}", new Object[] {query});
    statement.execute(query.toString());
  }

  void packed() {
    List<String> list = new ArrayList<>();
    list.add("a");
    many(list, "b");
    LOG.info(list.get(0));
  }

  void half() {
    List<String> list = new ArrayList<>();
    List<String> other = new ArrayList<>();
    first(list, other);
    LOG.info(list.get(0));
    LOG.info(other.get(0));
  }

  void single() {
    List<String> list = new ArrayList<>();
    many(list);
    LOG.info(list.get(0));
  }

  void map() {
    Map<String, String> map = new HashMap<>();
    map.put("a", "b");
    LOG.log(Level.INFO, "{0}", map);
    LOG.info(map.get("a"));
  }

  void guarded(Object value) {
    String text =
        switch (value) {
          case String s when s.equals("a") -> s.toLowerCase();
          case String s -> s.toUpperCase();
          default -> "";
        };
    LOG.info(text);
  }
}
