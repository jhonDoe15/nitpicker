package p;

import org.springframework.beans.factory.SmartInitializingSingleton;
import org.springframework.boot.ApplicationArguments;
import org.springframework.boot.ApplicationRunner;
import org.springframework.context.ApplicationContext;
import org.springframework.context.ApplicationContextAware;
import org.springframework.stereotype.Component;

@Component
class Registrar implements ApplicationContextAware, ApplicationRunner {
    private ApplicationContext ctx;

    @Override
    public void setApplicationContext(ApplicationContext ctx) {
        this.ctx = ctx;
    }

    @Override
    public void run(ApplicationArguments args) {
        ctx.getBeansOfType(Indicator.class).forEach((name, indicator) -> register(indicator));
        ctx.getBeanProvider(Indicator.class).orderedStream().forEach(this::register);
    }

    private void register(Indicator indicator) {
    }
}

@Component
class Wiring implements ApplicationContextAware, SmartInitializingSingleton {
    private ApplicationContext ctx;

    @Override
    public void setApplicationContext(ApplicationContext ctx) {
        this.ctx = ctx;
    }

    @Override
    public void afterSingletonsInstantiated() {
        ctx.getBeansOfType(Indicator.class);
    }

    Indicator find(String name) {
        return ctx.getBean(name, Indicator.class);
    }
}

@Component
class Lookup implements ApplicationContextAware {
    private ApplicationContext ctx;

    @Override
    public void setApplicationContext(ApplicationContext ctx) {
        this.ctx = ctx;
    }

    Object all() {
        return ctx.getBeansOfType(Indicator.class);
    }
}

interface Indicator {
}
