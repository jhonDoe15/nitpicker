package shop.wrapping;

import javax.annotation.concurrent.GuardedBy;
import lombok.Synchronized;

public class Sync {
  private final Object custom = new Object();
  private Object loose = new Object();

  @GuardedBy("$lock")
  private int count;

  @GuardedBy("custom")
  private int other;

  @GuardedBy("this")
  private int self;

  @GuardedBy("$LOCK")
  private static int total;

  @GuardedBy("Sync.class")
  private static int classTotal;

  @Synchronized
  public void inc() {
    count++;
    self++;
    other++;
  }

  @Synchronized("custom")
  public void incOther() {
    other++;
    count++;
  }

  @Synchronized
  public static void incTotal() {
    total++;
    classTotal++;
  }

  public void unguarded() {
    count++;
  }

  @Synchronized
  public void empty() {}

  @Synchronized("loose")
  public void onLoose() {
    count++;
  }

  public Runnable anonymous() {
    return new Runnable() {
      @GuardedBy("$lock")
      private int inner;

      @Synchronized
      @Override
      public void run() {
        inner++;
      }
    };
  }

  @Synchronized
  public void nestedLock() {
    synchronized (custom) {
      other++;
    }
  }
}
