package passes.values;

import lombok.EqualsAndHashCode;

@EqualsAndHashCode
public class Weight {
  private long grams;

  public boolean isHeavy() {
    return grams > 1000;
  }
}
