package shop.state.principals;

public interface Resolver {
  TokenPrincipal resolve(String subject);
}
