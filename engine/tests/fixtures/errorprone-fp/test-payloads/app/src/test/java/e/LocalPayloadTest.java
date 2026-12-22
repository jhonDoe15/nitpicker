package e;

import java.time.LocalDate;

class LocalPayloadTest {
  void payload() {
    new Day(LocalDate.now(), "/x");
  }
}
