package shop.contracts;

import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import org.springframework.context.annotation.Bean;

@Bean
@Retention(RetentionPolicy.RUNTIME)
public @interface Wired {}
