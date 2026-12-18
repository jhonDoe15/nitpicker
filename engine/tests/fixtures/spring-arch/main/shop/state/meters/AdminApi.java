package shop.state.meters;

import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import org.springframework.web.bind.annotation.RequestMapping;

@Retention(RetentionPolicy.RUNTIME)
@RequestMapping
public @interface AdminApi {
  String[] value() default {"/admin"};
}
