package e;

import java.time.LocalDateTime;
import java.time.ZonedDateTime;
import lombok.Builder;

@Builder
class Event {
  private ZonedDateTime timestamp;
  private String path;

  String path() { return path; }
}
