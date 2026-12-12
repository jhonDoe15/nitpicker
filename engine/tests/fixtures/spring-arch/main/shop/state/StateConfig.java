package shop.state;

import java.util.ArrayList;
import java.util.List;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.context.annotation.Import;
import org.springframework.context.annotation.Scope;
import org.springframework.web.context.annotation.RequestScope;

@Configuration
@Import(ImportedHolder.class)
public class StateConfig {
  private String configured;

  @Bean
  Ledger ledger() {
    return new Ledger(new LedgerStore());
  }

  @Bean
  @Scope("prototype")
  Draft draft(String name) {
    configured = name;
    return new Draft();
  }

  @Bean
  @RequestScope
  Basket basket() {
    return new Basket();
  }
}

class ImportedHolder {
  private final List<String> kept = new ArrayList<>();

  void keep(String name) {
    kept.add(name);
  }
}

class Draft {
  final List<String> lines = new ArrayList<>();
}

class Basket {
  private final List<String> items = new ArrayList<>();

  void add(String item) {
    items.add(item);
  }
}
