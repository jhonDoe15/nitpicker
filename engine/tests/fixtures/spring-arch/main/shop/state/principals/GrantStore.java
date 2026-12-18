package shop.state.principals;

import java.util.Set;

public interface GrantStore {
  void keep(Set<String> grants);
}
