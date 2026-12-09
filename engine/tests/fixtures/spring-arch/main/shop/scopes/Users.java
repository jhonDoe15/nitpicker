package shop.scopes;

import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.util.Collection;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import org.springframework.beans.factory.ObjectFactory;
import org.springframework.beans.factory.ObjectProvider;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.context.annotation.Lazy;
import org.springframework.stereotype.Component;
import org.springframework.stereotype.Service;

@Service
public class Users {
  @Autowired private Optional<Basket> optional;
  @jakarta.inject.Inject private Visit[] visits;
  @javax.inject.Inject private Optional<List<DeepVisit>> nested;
  @jakarta.annotation.Resource private BareCart bare;
  @javax.annotation.Resource private DefaultCart unknownProxy;
  @Autowired @Lazy private Ledger lazyLedger;
  @Autowired private Collection rawCollection;
  @Autowired private Map<String, ? extends Socket> sockets;
  @Autowired private jakarta.inject.Provider<Basket> provider;
  @Autowired private javax.inject.Provider<Basket> legacyProvider;
  private Basket notInjected;

  public Users(
      Beans beans,
      Cart cart,
      ObjectProvider<Basket> baskets,
      SessionBasket sessionBasket,
      SessionPass sessionPass,
      Tenant tenant,
      Draft draft,
      Shared shared,
      Single single,
      List<Visit> visitList,
      Set<? super Basket> supers,
      Account account,
      Checkout checkout,
      Badge badge,
      ProxiedVisit proxied,
      AbstractBag bag,
      Users self) {}

  @Autowired
  void setLedgers(Map<String, Ledger> ledgers) {}

  @Lazy
  @Autowired
  void setLazy(Basket basket) {}

  @Autowired
  void setFactory(ObjectFactory<Basket> baskets) {}

  @Autowired
  void setEager(@Lazy(false) Socket socket, @Lazy Basket basket, @Later Visit visit, @Eager Ledger ledger) {}

  @Lazy
  @Autowired
  Object lazyButReturns(Ledger ledger) {
    return ledger;
  }

  void notInjected(Basket basket) {}

  @Component
  static class Inner {
    Inner(Basket basket) {}
  }

  @Component
  @Scope2
  static class RequestInner {
    RequestInner(Basket basket) {}
  }
}

@Retention(RetentionPolicy.RUNTIME)
@Lazy
@interface Later {}

@Retention(RetentionPolicy.RUNTIME)
@Lazy(false)
@interface Eager {}

@Retention(RetentionPolicy.RUNTIME)
@PerRequest
@interface Scope2 {}

@Component
class Choosing {
  Choosing() {}

  @Autowired
  Choosing(Ledger ledger) {}

  Choosing(Basket basket) {}
}

@Component
class Ambiguous {
  Ambiguous(Ledger ledger) {}

  Ambiguous(Basket basket) {}
}

@Component
class LazyConstructor {
  @Lazy
  LazyConstructor(Basket basket) {}
}

@Component
class Generic<T extends Basket, L extends List<Ledger>> {
  @Autowired private T held;
  @Autowired private L ledgers;
  @Autowired private List<T> many;
}

@Component
@Scope3
class RequestUser {
  RequestUser(Basket basket) {}
}

@Retention(RetentionPolicy.RUNTIME)
@org.springframework.context.annotation.Scope("request")
@interface Scope3 {}
