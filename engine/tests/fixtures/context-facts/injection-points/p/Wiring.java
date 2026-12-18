package p;

import java.util.Optional;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.stereotype.Component;

@Component
class Notifier {
    @Autowired
    private Optional<Mail> backup;
    private Optional<Mail> cached;

    Notifier(Optional<Mail> mail) {}
    void send(Optional<Mail> mail) {}
}

@Component
class Sender {
    @Autowired
    Sender(Optional<Mail> mail, int ignored) {}
    Sender(Optional<Mail> mail) {}
}

@Configuration
class Setup {
    @Bean
    Notifier notifier(Optional<Mail> mail) {
        return new Notifier(mail);
    }
}

class Plain {
    Plain(Optional<Mail> mail) {}
}

@Component
class Twice {
    Twice() {}

    Twice(Optional<Mail> mail) {}
}

class Mail {
}
