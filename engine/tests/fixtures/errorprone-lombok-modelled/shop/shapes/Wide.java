package shop.shapes;

import javax.annotation.concurrent.GuardedBy;
import lombok.Locked.*;

class Wide {
  @GuardedBy("$lock")
  private int count;

  @Read
  int read() {
    return count;
  }
}
