package shop.state.evidence;

import java.util.Map;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;

@RestController
public class StatusController {
  private final StatusService statuses;

  public StatusController(StatusService statuses) {
    this.statuses = statuses;
  }

  @PostMapping("/status")
  public void post(@RequestBody String details) {
    statuses.report("NIGHTLY", details);
    statuses.remember(details);
  }

  @PostMapping("/status/user")
  public void postFor(@RequestParam String user, @RequestBody String details) {
    statuses.reportFor(user, details);
  }

  @PostMapping("/status/all")
  public void postAll(@RequestBody Map<String, Status> all) {
    statuses.reportAll(all);
  }
}
