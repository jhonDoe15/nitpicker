package p;

import java.util.HashMap;
import java.util.Map;
import org.springframework.batch.core.configuration.annotation.StepScope;
import org.springframework.beans.factory.config.ConfigurableBeanFactory;
import org.springframework.context.annotation.Scope;
import org.springframework.context.annotation.ScopedProxyMode;
import org.springframework.stereotype.Component;

@Component
@Scope(proxyMode = ScopedProxyMode.TARGET_CLASS)
class OnlyProxy {
    private final Map<String, String> items = new HashMap<>();

    void put(String key) { items.put(key, key); }
}

@Component
@Scope(ConfigurableBeanFactory.SCOPE_SINGLETON)
class SingletonConstant {
    private final Map<String, String> items = new HashMap<>();

    void put(String key) { items.put(key, key); }
}

@Component
@StepScope
class PerStep {
    private final Map<String, String> items = new HashMap<>();

    void put(String key) { items.put(key, key); }
}

@Component
@Scope(ConfigurableBeanFactory.SCOPE_PROTOTYPE)
class Prototype {
    private final Map<String, String> items = new HashMap<>();

    void put(String key) { items.put(key, key); }
}
