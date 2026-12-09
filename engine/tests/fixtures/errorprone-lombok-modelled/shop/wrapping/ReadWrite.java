package shop.wrapping;

import javax.annotation.concurrent.GuardedBy;
import lombok.Locked;

public class ReadWrite {
  @GuardedBy("$lock")
  private int count;

  @Locked.Read
  public int get() {
    return count;
  }

  @Locked.Write
  public void set(int value) {
    count = value;
  }

  @Locked.Write
  public void inc() {
    count++;
  }

  public int unguarded() {
    return count;
  }
}
