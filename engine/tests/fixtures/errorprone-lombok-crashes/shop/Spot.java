package shop;

import lombok.AllArgsConstructor;
import lombok.NonNull;

@AllArgsConstructor
class Spot {
  @NonNull private String name;

  record Pair(@NonNull String left) {}
}
