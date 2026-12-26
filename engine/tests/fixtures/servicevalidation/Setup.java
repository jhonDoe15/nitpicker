import org.springframework.validation.beanvalidation.MethodValidationPostProcessor;

class Setup {
    void configure(MethodValidationPostProcessor processor) {
        processor.setValidatedAnnotationType(Deprecated.class);
    }
}
