package app;

import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;

class Silent {
    private Proxied proxied = new Proxied();

    void setProxied(Proxied other) {
        this.proxied = other;
    }

    void plain() {
        new Plain(this);
        new Injected() {};
    }

    @Bean
    Injected injected() {
        return new Injected();
    }
}

@Configuration
class Wiring {
    Object build() {
        return new Injected();
    }
}

class InjectedFactory {
    Object make() {
        return new Injected();
    }
}

class Filled {
    void run(Object gateway) {
        Handed handed = new Handed();
        handed.gateway = gateway;
    }
}

class Factoried implements org.springframework.beans.factory.FactoryBean<Injected> {
    public Injected getObject() {
        return new Injected();
    }
}
