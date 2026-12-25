package shop;

import org.springframework.boot.ApplicationArguments;
import org.springframework.boot.ApplicationRunner;
import org.springframework.stereotype.Component;

@Component
public class StartCredits implements ApplicationRunner {
    private final Accounts accounts;

    public StartCredits(Accounts accounts) {
        this.accounts = accounts;
    }

    @Override
    public void run(ApplicationArguments arguments) {
        Account account = accounts.findByName("demo").orElseThrow();
        account.setCredits(account.getCredits() + 100);
        accounts.save(account);
    }
}
