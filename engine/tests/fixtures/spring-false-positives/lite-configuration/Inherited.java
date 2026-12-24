package shop;

import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;

@Bean
@Retention(RetentionPolicy.RUNTIME)
@interface SharedBean {}

abstract class BaseBeans {
    @Bean
    Object base() {
        return new Object();
    }
}

interface DefaultBeans {
    @Bean
    default Object shared() {
        return new Object();
    }
}

interface AbstractBeans {
    @Bean
    Object promised();
}

@Configuration // reported: superclass
class FromSuperclass extends BaseBeans {}

@Configuration // reported: interface
class FromInterface implements DefaultBeans {}

@Configuration // reported: composed
class FromComposed {
    @SharedBean
    Object composed() {
        return new Object();
    }
}

@Configuration(proxyBeanMethods = false)
class LiteFromSuperclass extends BaseBeans {}

@Configuration
class Replaced extends BaseBeans {
    @Override
    Object base() {
        return new Object();
    }
}

@Configuration
class Promised implements AbstractBeans {
    @Override
    public Object promised() {
        return new Object();
    }
}

abstract class NoBeans {
    Object plain() {
        return new Object();
    }
}

@Configuration
class FromPlain extends NoBeans {}
