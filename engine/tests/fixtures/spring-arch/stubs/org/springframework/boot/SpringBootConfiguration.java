package org.springframework.boot;

import java.lang.annotation.*;
import org.springframework.context.annotation.Configuration;

@Retention(RetentionPolicy.RUNTIME)
@Target(ElementType.TYPE)
@Configuration
public @interface SpringBootConfiguration {}
