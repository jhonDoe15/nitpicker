package shop.shapes;

import javax.annotation.concurrent.GuardedBy;
import lombok.*;

class Reading {
  @GuardedBy("$lock")
  private int count;

  @Locked.Read
  int read() {
    return count;
  }

  @Locked.Write
  void write() {
    count++;
  }
}
