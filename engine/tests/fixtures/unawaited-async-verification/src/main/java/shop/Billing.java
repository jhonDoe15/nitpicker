package shop;

import org.springframework.scheduling.annotation.Async;
import org.springframework.stereotype.Service;

@Service
class Billing {
    private final Mailer mailer;

    Billing(Mailer mailer) {
        this.mailer = mailer;
    }

    @Async
    public void pay(String user) {
        mailer.receipt(user);
    }
}
