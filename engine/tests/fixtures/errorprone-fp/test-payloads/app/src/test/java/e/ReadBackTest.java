package e;

import java.time.OffsetDateTime;

class ReadBackTest {
  void readBack() {
    Stamp stamp = new Stamp(OffsetDateTime.now(), "/x");
    stamp.at();
  }
}
