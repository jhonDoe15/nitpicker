package shop.scopes;

import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import org.springframework.context.annotation.Scope;
import org.springframework.context.annotation.ScopedProxyMode;
import org.springframework.stereotype.Component;
import org.springframework.web.context.annotation.RequestScope;
import org.springframework.web.context.annotation.SessionScope;

@Component
@Scope("request")
public class Beans {}

@Component
@Scope(scopeName = "request")
class Basket {}

@Component
@RequestScope
class Cart {}

@Component
@RequestScope(proxyMode = ScopedProxyMode.NO)
class BareCart {}

@Component
@SessionScope(proxyMode = ScopedProxyMode.DEFAULT)
class DefaultCart {}

@Component
@Scope(value = "session", proxyMode = ScopedProxyMode.TARGET_CLASS)
class SessionBasket {}

@Component
@Scope(value = "session", proxyMode = ScopedProxyMode.INTERFACES)
class SessionPass {}

@Component
@Scope("tenant")
class Tenant {}

@Component
@Scope("prototype")
class Draft {}

@Component
@Scope("application")
class Shared {}

@Component
@Scope("singleton")
class Single {}

@Component
@Scope("websocket")
class Socket {}

@Component
@Scope("session")
class Ledger {}

@Retention(RetentionPolicy.RUNTIME)
@Scope("request")
@interface PerRequest {}

@Retention(RetentionPolicy.RUNTIME)
@PerRequest
@interface DeepRequest {}

@Retention(RetentionPolicy.RUNTIME)
@Scope("request")
@interface ProxiedRequest {
  ScopedProxyMode mode() default ScopedProxyMode.INTERFACES;
}

@Component
@PerRequest
class Visit {}

@Component
@DeepRequest
class DeepVisit {}

@Component
@ProxiedRequest
class ProxiedVisit {}

@Component
@Scope("request")
abstract class AbstractBag {}

@Scope("request")
class Plain {}

interface Account {}

@Component
@Scope("request")
class RequestAccount implements Account {}

@Component
class SharedAccount implements Account {}

interface Checkout {}

@Component
@Scope("request")
class RequestCheckout implements Checkout {}

interface Badge {}

@Component
@Scope("request")
class RequestBadge implements Badge {}

@Component
@Scope("session")
class SessionBadge implements Badge {}
