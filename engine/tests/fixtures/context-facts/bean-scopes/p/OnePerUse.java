package p;

import org.springframework.beans.factory.config.ConfigurableBeanFactory;
import org.springframework.batch.core.configuration.annotation.JobScope;
import org.springframework.batch.core.configuration.annotation.StepScope;
import org.springframework.context.annotation.Scope;
import org.springframework.stereotype.Component;
import org.springframework.stereotype.Service;
import org.springframework.web.context.WebApplicationContext;
import org.springframework.web.context.annotation.RequestScope;
import org.springframework.web.context.annotation.SessionScope;

@Component
@Scope("prototype")
class Written {
    private String user;

    void remember(String name) { this.user = name; }
}

@Service
@Scope(value = "prototype")
class NamedValue {
    private String user;

    void remember(String name) { this.user = name; }
}

@Component
@Scope(scopeName = "request", proxyMode = org.springframework.context.annotation.ScopedProxyMode.TARGET_CLASS)
class NamedScope {
    private String user;

    void remember(String name) { this.user = name; }
}

@Component
@Scope(ConfigurableBeanFactory.SCOPE_PROTOTYPE)
class Constant {
    private String user;

    void remember(String name) { this.user = name; }
}

@Component
@Scope(value = WebApplicationContext.SCOPE_SESSION)
class WebConstant {
    private String user;

    void remember(String name) { this.user = name; }
}

@Component
@RequestScope
class PerRequest {
    private String user;

    void remember(String name) { this.user = name; }
}

@Component
@SessionScope
class PerSession {
    private String user;

    void remember(String name) { this.user = name; }
}

@Component
@StepScope
class PerStep {
    private int read;

    void next() { read++; }
}

@Component
@JobScope
class PerJob {
    private int read;

    void next() { read++; }
}

@Component
@Scope("tenant")
class OwnScope {
    private String user;

    void remember(String name) { this.user = name; }
}
