package shop.state.principals;

import java.util.Set;

public class TokenPrincipal {
  private Set<String> grants;

  public void setGrants(Set<String> grants) {
    this.grants = grants;
  }
}
