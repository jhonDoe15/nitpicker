package shop.scopes;

import java.util.List;
import java.util.function.Supplier;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.ComponentScan;
import org.springframework.context.annotation.ComponentScans;
import org.springframework.context.annotation.Configuration;
import org.springframework.context.annotation.Lazy;
import org.springframework.context.annotation.Scope;
import org.springframework.context.annotation.ScopedProxyMode;

@Configuration
@ComponentScan
@ComponentScans({@ComponentScan(scopedProxy = ScopedProxyMode.NO), @ComponentScan("shop")})
public class Config {
  @Bean
  @Scope("request")
  Receipt receipt() {
    return new Receipt();
  }

  @Bean
  @Scope("request")
  Runnable task() {
    return () -> {};
  }

  @Bean
  @PerRequest
  Supplier<String> names() {
    return () -> "";
  }

  @Bean
  Pricing pricing(Basket basket, Receipt receipt, Cart cart) {
    return new Pricing();
  }

  @Bean
  @Scope("request")
  Pricing requestPricing(Basket basket) {
    return new Pricing();
  }

  @Bean
  @Scope("application")
  Object audit(Runnable task, Supplier<String> names, List<?> anything) {
    return task;
  }

  @Bean
  @Lazy
  Object lazyAudit(Basket basket) {
    return basket;
  }

  @Bean
  @Scope("prototype")
  Object perUse(Basket basket) {
    return basket;
  }

  @Bean
  @Scope(value = "request", proxyMode = ScopedProxyMode.TARGET_CLASS)
  Coupon coupon() {
    return new Coupon();
  }

  @Bean
  Object couponUser(Coupon coupon, Plain plain) {
    return coupon;
  }

  static class Nested {
    @Bean
    Object nestedBean(Ledger ledger) {
      return ledger;
    }
  }
}

class Receipt {}

class Pricing {}

class Coupon {}
