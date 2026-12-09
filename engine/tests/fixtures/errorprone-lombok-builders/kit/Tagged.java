package kit;

import java.util.Set;
import lombok.Singular;
import lombok.experimental.SuperBuilder;

@SuperBuilder
public class Tagged {
  @Singular private Set<String> tags;

  public abstract static class TaggedBuilder<C extends Tagged, B extends TaggedBuilder<C, B>> {
    public B custom(String value) {
      return self();
    }
  }
}
