package shop.state.meters;

import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;

@RestController
public class SettingsController {
  private final SettingsStore store;
  private final Meters meters;
  private final RateGate gate;

  public SettingsController(SettingsStore store, Meters meters, RateGate gate) {
    this.store = store;
    this.meters = meters;
    this.gate = gate;
  }

  @PostMapping(path = "/management/settings/refresh")
  public void refresh(@RequestParam String kind) {
    store.reload(kind);
  }

  @AdminApi
  public void viaDefault(@RequestParam String kind, @RequestParam String value) {
    store.fallback(kind, value);
  }

  @PostMapping("/settings")
  public void change(@RequestParam String kind, @RequestParam String value) {
    if (gate.allow(kind)) {
      meters.count("settings", kind);
      store.override(kind, value);
      store.reloadShared(kind);
    }
  }
}
