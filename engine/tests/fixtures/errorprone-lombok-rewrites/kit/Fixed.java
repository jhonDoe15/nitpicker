package kit;

import lombok.Builder;
import lombok.Setter;

@Setter
@Builder
class Fixed {
  /** The size. */
  private final int size = 1;

  /** The depth. */
  private final int depth;
}
