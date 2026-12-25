package shop;

import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

@Service
public class Inner {
    private final Accounts accounts;

    public Inner(Accounts accounts) {
        this.accounts = accounts;
    }

    @Transactional
    void changeUnderTheLockOfTheCaller(Long id, int amount) {
        Account account = accounts.findById(id).orElseThrow();
        account.setCredits(account.getCredits() - amount);
    }
}
