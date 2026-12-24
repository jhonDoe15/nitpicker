package app;

import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.stereotype.Component;

@Component
class Injected {
    @Autowired
    private Object gateway;
}
