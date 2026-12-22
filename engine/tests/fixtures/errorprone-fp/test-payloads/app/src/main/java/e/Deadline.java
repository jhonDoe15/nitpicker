package e;

import java.time.LocalDateTime;
import java.time.ZoneOffset;
import lombok.Builder;

@Builder
class Deadline {
  private LocalDateTime due;

  boolean late() { return LocalDateTime.now(ZoneOffset.UTC).isAfter(due); }
}
