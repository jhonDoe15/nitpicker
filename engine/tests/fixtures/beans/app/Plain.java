package app;

import org.springframework.stereotype.Component;

@Component
class Plain {
    private final Object part;

    @org.springframework.beans.factory.annotation.Autowired
    Plain(Object part) {
        this.part = part;
    }
}
