package org.springframework.data.jpa.repository;

import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;

@Retention(RetentionPolicy.RUNTIME)
public @interface Modifying {
    boolean clearAutomatically() default false;

    boolean flushAutomatically() default false;
}
