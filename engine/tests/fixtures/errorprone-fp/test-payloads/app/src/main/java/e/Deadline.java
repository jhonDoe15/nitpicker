package e;

import java.time.LocalDate;
import java.time.ZoneOffset;
import java.time.ZonedDateTime;
import lombok.Builder;

@Builder
class Deadline {
  private ZonedDateTime due;

  boolean late() { return due.toLocalDate().isBefore(LocalDate.now(ZoneOffset.UTC)); }
}
