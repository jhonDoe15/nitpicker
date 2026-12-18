package shop.state.principals;

import java.util.Set;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RestController;

@RestController
public class GrantController {
  private final Resolver resolver;
  private final GrantStore store;

  public GrantController(Resolver resolver, GrantStore store) {
    this.resolver = resolver;
    this.store = store;
  }

  @PostMapping("/grants")
  public void grant(@RequestBody Set<String> grants) {
    resolver.resolve("subject").setGrants(grants);
    store.keep(grants);
  }
}
