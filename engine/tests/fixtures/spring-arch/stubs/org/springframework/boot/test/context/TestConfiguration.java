package org.springframework.boot.test.context;

import java.lang.annotation.*;
import org.springframework.context.annotation.Configuration;

@Retention(RetentionPolicy.RUNTIME)
@Target(ElementType.TYPE)
@Configuration
public @interface TestConfiguration {}
