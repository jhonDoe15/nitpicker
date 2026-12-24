package app;

class ByHand {
    void wire(org.springframework.beans.factory.config.AutowireCapableBeanFactory factory) {
        factory.autowireBean(new Injected());
    }
}
