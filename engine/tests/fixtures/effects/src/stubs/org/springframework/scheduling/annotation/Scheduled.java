package org.springframework.scheduling.annotation;

public @interface Scheduled {
    long fixedDelay() default 0;
}
