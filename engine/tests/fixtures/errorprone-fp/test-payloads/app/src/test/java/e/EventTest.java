package e;

import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.OffsetDateTime;
import java.time.ZoneOffset;
import java.time.ZonedDateTime;

class EventTest {
  void builderPayload() {
    Event event = Event.builder().timestamp(ZonedDateTime.now()).path("/x").build();
    event.path();
  }

  void recordPayload() {
    Stamp stamp = new Stamp(OffsetDateTime.now(), "/x");
    stamp.path();
  }

  void classWithLogic() {
    Deadline.builder().due(ZonedDateTime.now()).build();
  }

  void derived() {
    Event.builder().timestamp(ZonedDateTime.now().minusDays(1)).build();
  }

  void mixed() {
    Event.builder().timestamp(ZonedDateTime.now()).path(LocalDate.now(ZoneOffset.UTC).toString()).build();
  }

  void kept() {
    LocalDateTime now = LocalDateTime.now();
  }
}
