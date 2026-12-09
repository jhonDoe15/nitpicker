package shop.requests;

import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;

@RestController
public class LocatorController {
  @PostMapping("/locator/audit")
  public void audit(@RequestBody VisitDto visit) {
    Services.audit.record(visit.id());
  }

  @PostMapping("/locator/recent")
  public void recent(@RequestParam String page) {
    Services.RECENT.add(page);
  }
}
