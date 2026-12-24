package p;

import org.springframework.beans.factory.config.ConfigurableBeanFactory;
import org.springframework.context.annotation.Scope;
import org.springframework.context.annotation.ScopedProxyMode;
import org.springframework.stereotype.Component;
import org.springframework.stereotype.Service;
import org.springframework.web.context.annotation.ApplicationScope;

@Service
class NoScope {
    private String user;

    void remember(String name) { this.user = name; }
}

@Component
@Scope("singleton")
class Singleton {
    private String user;

    void remember(String name) { this.user = name; }
}

@Component
@Scope(ConfigurableBeanFactory.SCOPE_SINGLETON)
class SingletonConstant {
    private String user;

    void remember(String name) { this.user = name; }
}

@Component
@Scope(proxyMode = ScopedProxyMode.TARGET_CLASS)
class OnlyProxy {
    private String user;

    void remember(String name) { this.user = name; }
}

@Component
@ApplicationScope
class PerApplication {
    private String user;

    void remember(String name) { this.user = name; }
}

@Component
@Scope("prototype")
class StaticInPrototype {
    private static int made;

    void count() { made++; }
}
