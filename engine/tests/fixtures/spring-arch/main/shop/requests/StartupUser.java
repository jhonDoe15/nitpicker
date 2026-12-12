package shop.requests;

import jakarta.annotation.PostConstruct;
import org.springframework.boot.ApplicationArguments;
import org.springframework.boot.ApplicationRunner;
import org.springframework.stereotype.Component;
import org.springframework.web.context.request.RequestAttributes;
import org.springframework.web.context.request.RequestContextHolder;

@Component
public class StartupUser implements ApplicationRunner {
  static RequestAttributes loaded;
  static RequestAttributes started;

  @PostConstruct
  void load() {
    loaded = RequestContextHolder.getRequestAttributes();
  }

  @Override
  public void run(ApplicationArguments arguments) {
    started = RequestContextHolder.getRequestAttributes();
  }
}
