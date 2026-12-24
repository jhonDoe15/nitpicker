package p;

import org.springframework.context.annotation.Scope;
import org.springframework.stereotype.Component;
import org.springframework.web.context.WebApplicationContext;

@Component
@Scope("application")
class Named {
    private String user;

    void remember(String name) { this.user = name; }
}

@Component
@Scope(WebApplicationContext.SCOPE_APPLICATION)
class Constant {
    private String user;

    void remember(String name) { this.user = name; }
}
