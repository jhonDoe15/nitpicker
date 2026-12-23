package p;

import jakarta.validation.constraints.NotNull;
import org.springframework.boot.context.properties.ConfigurationProperties;
import org.springframework.boot.context.properties.bind.DefaultValue;
import org.springframework.validation.annotation.Validated;

@Validated
@ConfigurationProperties("feature")
class Props {
  @NotNull private Boolean enabled;
  private Boolean optional;
  private Boolean preset = Boolean.TRUE;
  private Boolean literal = false;
  private Boolean cleared = null;
}

@ConfigurationProperties("loose")
class Unvalidated {
  @NotNull private Boolean enabled;
}

class Plain {
  @NotNull private Boolean enabled;
  private Boolean preset = true;
}

@Validated
@ConfigurationProperties("rec")
record Settings(
    @NotNull Boolean required,
    @DefaultValue("true") Boolean defaulted,
    @DefaultValue Boolean bare,
    Boolean open) {}
