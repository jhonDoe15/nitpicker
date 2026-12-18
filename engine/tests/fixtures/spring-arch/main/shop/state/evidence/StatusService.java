package shop.state.evidence;

import java.util.Map;
import org.springframework.stereotype.Service;

@Service
public class StatusService {
  public void report(String name, String details) {
    Locator.registry.update("STATUS", idFor(name), new Status(name, details));
    Locator.registry.rows().put(idFor(name), new Status(name, details));
    Locator.registry().rows().putIfAbsent(idFor(name), new Status(name, details));
    Locator.registry.entries.put(idFor(name), new Status(name, details));
  }

  public void reportFor(String user, String details) {
    Locator.byUser.rows().put(user, new Status(user, details));
  }

  public void reportAll(Map<String, Status> statuses) {
    Locator.copied.rows().putAll(statuses);
  }

  public void remember(String details) {
    Locator.lastDetails = details;
  }

  private String idFor(String name) {
    return name.toLowerCase();
  }
}
