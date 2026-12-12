package org.springframework.test.context.junit.jupiter;

import java.lang.annotation.*;
import org.junit.jupiter.api.extension.ExtendWith;
import org.springframework.test.context.ContextConfiguration;

@Retention(RetentionPolicy.RUNTIME)
@Target(ElementType.TYPE)
@Inherited
@ExtendWith(SpringExtension.class)
@ContextConfiguration
public @interface SpringJUnitConfig {}
