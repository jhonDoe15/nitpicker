package shop;

import com.example.common.OrderValidator;
import org.springframework.web.bind.WebDataBinder;
import org.springframework.web.bind.annotation.ControllerAdvice;
import org.springframework.web.bind.annotation.InitBinder;

@ControllerAdvice
class BinderValidator {
    @InitBinder
    void bind(WebDataBinder binder) {
        binder.replaceValidators(new OrderValidator());
    }
}
