package shop.billing.config;

import org.springframework.context.annotation.Configuration;
import shop.orders.internal.Core;

@Configuration
public class BillingWiring {
  Core core = new Core();
}
