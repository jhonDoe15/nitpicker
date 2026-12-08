package shop.tests.dirty;

import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import org.springframework.test.annotation.DirtiesContext;

@Retention(RetentionPolicy.RUNTIME)
@DirtiesContext
@interface ResetsContext {}
