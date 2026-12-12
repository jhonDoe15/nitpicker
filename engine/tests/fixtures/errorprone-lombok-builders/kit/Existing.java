package kit;

import lombok.Builder;

public class Existing {
  @Builder
  public static Existing make(Integer first, boolean flag, String last) {
    return new Existing();
  }

  public static class ExistingBuilder {
    private Integer first;

    public void flag(boolean value) {}
  }
}
