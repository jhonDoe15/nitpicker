package shop.state.principals;

import java.util.Set;

public class MemoryGrantStore implements GrantStore {
  private Set<String> last;

  @Override
  public void keep(Set<String> grants) {
    last = grants;
  }
}
