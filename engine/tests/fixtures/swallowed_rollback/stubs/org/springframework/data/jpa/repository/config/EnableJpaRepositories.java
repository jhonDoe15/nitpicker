package org.springframework.data.jpa.repository.config;

import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;

@Retention(RetentionPolicy.RUNTIME)
public @interface EnableJpaRepositories {
    String[] basePackages() default {};

    String transactionManagerRef() default "transactionManager";
}
