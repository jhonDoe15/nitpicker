package shop.jdk;

import lombok.NonNull;

public class Ticket {
  public static boolean open(@NonNull String id) {
    return id == null;
  }

  private Ticket() {}
}
