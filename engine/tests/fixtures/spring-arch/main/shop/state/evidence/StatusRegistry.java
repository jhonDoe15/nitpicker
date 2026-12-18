package shop.state.evidence;

import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

public class StatusRegistry {
  public final Map<String, Status> entries = new ConcurrentHashMap<>();

  public void update(String type, String id, Status status) {
    entries.put(type + ":" + id, status);
  }

  public Map<String, Status> rows() {
    return entries;
  }
}
