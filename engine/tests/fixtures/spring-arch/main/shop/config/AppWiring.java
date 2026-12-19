package shop.config;

import org.springframework.context.annotation.Configuration;
import shop.orders.internal.Core;

@Configuration
public class AppWiring {
  Core core = new Core();
}
