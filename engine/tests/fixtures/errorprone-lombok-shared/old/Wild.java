package old;

import lombok.*;

@Getter
@Setter
class Wild {
  private @NonNull @Tag(java.util.Map.class) String name;
}
