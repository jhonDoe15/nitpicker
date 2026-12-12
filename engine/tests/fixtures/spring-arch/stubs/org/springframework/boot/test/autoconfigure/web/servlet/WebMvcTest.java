package org.springframework.boot.test.autoconfigure.web.servlet;

import java.lang.annotation.*;
import org.junit.jupiter.api.extension.ExtendWith;
import org.springframework.test.context.BootstrapWith;
import org.springframework.test.context.junit.jupiter.SpringExtension;

@Retention(RetentionPolicy.RUNTIME)
@Target(ElementType.TYPE)
@Inherited
@BootstrapWith
@ExtendWith(SpringExtension.class)
public @interface WebMvcTest {}
