package shop;

import lombok.Builder;
import lombok.SneakyThrows;
import org.jetbrains.annotations.TestOnly;
import org.springframework.context.event.EventListener;

public class Coated {
  @SneakyThrows
  public void quiet() {}

  @lombok.Synchronized
  public void written() {}

  @Builder.Default
  public void member() {}

  @EventListener
  public void started() {}

  @Unknown
  public void unknown() {}

  @TestOnly
  public void tested() {}
}
