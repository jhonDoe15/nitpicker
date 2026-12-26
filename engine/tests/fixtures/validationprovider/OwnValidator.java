package shop;

import org.springframework.validation.Errors;
import org.springframework.validation.Validator;

public class OwnValidator implements Validator {
    public boolean supports(Class<?> type) {
        return true;
    }

    public void validate(Object target, Errors errors) {
        errors.reject("no");
    }
}
