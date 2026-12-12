package shop.wrapping;

import java.util.concurrent.locks.ReentrantLock;
import javax.annotation.concurrent.GuardedBy;
import lombok.Locked;

public class Named {
  private final ReentrantLock guard = new ReentrantLock();

  @GuardedBy("guard")
  private int count;

  @Locked("guard")
  public void inc() {
    count++;
  }

  public void unguarded() {
    count++;
  }
}
