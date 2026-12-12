package org.springframework.web.context.annotation;

import java.lang.annotation.*;
import org.springframework.context.annotation.Scope;
import org.springframework.context.annotation.ScopedProxyMode;

@Retention(RetentionPolicy.RUNTIME)
@Target({ElementType.TYPE, ElementType.METHOD})
@Scope("session")
public @interface SessionScope {
  ScopedProxyMode proxyMode() default ScopedProxyMode.TARGET_CLASS;
}
