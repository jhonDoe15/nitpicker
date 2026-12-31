package unresolved;

import unresolved.api.Client;

public final class Uses {
  private Uses() {}

  public static Client run(Object log) {
    return new Client(null, log);
  }
}
