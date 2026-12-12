package shop.tests.dirty;

import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import org.springframework.test.context.bean.override.mockito.MockitoBean;

@Retention(RetentionPolicy.RUNTIME)
@MockitoBean
@interface ReplacedService {}
