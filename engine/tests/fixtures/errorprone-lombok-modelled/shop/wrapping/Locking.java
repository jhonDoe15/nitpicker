package shop.wrapping;

import javax.annotation.concurrent.GuardedBy;
import lombok.Locked;

public class Locking {
  @GuardedBy("$lock")
  private int count;

  @GuardedBy("$LOCK")
  private static int total;

  @GuardedBy("this")
  private int self;

  @Locked
  public void inc() {
    count++;
    self++;
  }

  @Locked
  public static void incTotal() {
    total++;
  }

  public void unguarded() {
    count++;
  }

  @Locked
  public void empty() {}

  @Locked
  public int sleep() throws InterruptedException {
    Thread.sleep(1);
    return count;
  }
}
