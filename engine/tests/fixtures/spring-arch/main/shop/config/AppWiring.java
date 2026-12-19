package shop.config;

import org.springframework.context.annotation.Configuration;
import shop.orders.internal.Core;

@Configuration
public class AppWiring {
  Core core = new Core();

  static class Props {
    Core nested = new Core();
  }

  Runnable task = new Runnable() {
    Core inner = new Core();

    public void run() {}
  };
}
