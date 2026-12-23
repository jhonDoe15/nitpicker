package shop;

import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.scheduling.annotation.EnableScheduling;

@Configuration
@EnableScheduling
class SchedulingConfig {}

@Configuration
class PlainMethods {
    Object build() {
        return new Object();
    }

    static class Nested {
        @Bean
        Object nested() {
            return new Object();
        }
    }
}

@Configuration // reported
class Beans {
    @Bean
    Object one() {
        return new Object();
    }
}

@Configuration(proxyBeanMethods = false)
class Lite {
    @Bean
    Object one() {
        return new Object();
    }
}
