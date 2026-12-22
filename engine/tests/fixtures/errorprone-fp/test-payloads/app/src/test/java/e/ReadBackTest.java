package e;

import java.time.LocalDateTime;

class ReadBackTest {
  void readBack() {
    Stamp stamp = new Stamp(LocalDateTime.now(), "/x");
    stamp.at();
  }
}
