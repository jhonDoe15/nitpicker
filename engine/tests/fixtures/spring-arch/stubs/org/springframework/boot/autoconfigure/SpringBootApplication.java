package org.springframework.boot.autoconfigure;

import java.lang.annotation.*;
import org.springframework.boot.SpringBootConfiguration;

@Retention(RetentionPolicy.RUNTIME)
@Target(ElementType.TYPE)
@SpringBootConfiguration
public @interface SpringBootApplication {}
