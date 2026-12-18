package shop.state.meters;

import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;

@RestController
@RequestMapping("/admin/settings")
public class SettingsAdminController {
  private final SettingsStore store;

  public SettingsAdminController(SettingsStore store) {
    this.store = store;
  }

  @PostMapping("/reload")
  public void reload(@RequestParam String kind) {
    store.reload(kind);
    store.reloadShared(kind);
  }
}
