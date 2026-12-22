package e;

import java.time.ZonedDateTime;

class Emitter {
  Event emit() {
    return Event.builder().timestamp(ZonedDateTime.now()).path("/x").build();
  }
}
