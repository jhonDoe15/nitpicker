package shop.state.principals;

import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;

@Configuration
public class SecurityConfig {
  @Bean
  public Resolver resolver() {
    return subject -> new TokenPrincipal();
  }

  @Bean
  public GrantStore grantStore() {
    return new MemoryGrantStore();
  }
}
