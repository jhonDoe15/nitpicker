package shop;

import jakarta.persistence.EntityManager;
import java.util.HashMap;
import java.util.Map;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

@Service
public class Silent {
    private final Accounts accounts;
    private final EntityManager entities;

    public Silent(Accounts accounts, EntityManager entities) {
        this.accounts = accounts;
        this.entities = entities;
    }

    private final Map<Long, Account> cache = new HashMap<>();

    public void changedButNeverSaved(Long id, int bonus) {
        Account account = accounts.findById(id).orElseThrow();
        account.setCredits(account.getCredits() + bonus);
    }

    @Transactional(readOnly = true)
    public Account changedInAReadOnlyTransaction(Long id, int bonus) {
        Account account = accounts.findById(id).orElseThrow();
        account.setCredits(account.getCredits() + bonus);
        return account;
    }

    @Transactional
    public Account detachedBeforeTheChange(Long id, int bonus) {
        Account account = accounts.findById(id).orElseThrow();
        entities.detach(account);
        account.setCredits(account.getCredits() + bonus);
        return account;
    }

    @Transactional
    public void lockedByAMethodWithoutAQuery(Long id, int bonus) {
        accounts.lockAccount(id);
        Account account = accounts.findById(id).orElseThrow();
        account.setCredits(account.getCredits() + bonus);
    }

    @Transactional
    public void columnThatIsNotStored(Long id) {
        Account account = accounts.findById(id).orElseThrow();
        account.setShown(account.getShown() + 1);
    }

    @Transactional
    public void numberOfTheRequest(Long id, int credits) {
        Account account = accounts.findById(id).orElseThrow();
        account.setCredits(credits);
    }

    @Transactional
    public void numberOfAnotherRow(Long id, int bonus) {
        Account account = accounts.findById(id).orElseThrow();
        account.setCredits(account.getParent().getCredits() + bonus);
    }

    public void numberOfAllRows(Long id) {
        Account account = accounts.findById(id).orElseThrow();
        account.setCredits((int) accounts.count() + 1);
        accounts.save(account);
    }

    public void newRow(Long parent) {
        Account account = new Account();
        account.setCredits(accounts.findById(parent).orElseThrow().getCredits() + 1);
        accounts.save(account);
    }

    public void newRowCountedUp(int[] amounts) {
        Account account = new Account();
        for (int amount : amounts) {
            account.setCredits(account.getCredits() + amount);
        }
        accounts.save(account);
    }

    @Transactional
    public void placeInAnOrder(Long id) {
        Account account = accounts.findById(id).orElseThrow();
        account.setPosition(account.getPosition() + 1);
    }

    @Transactional
    public void levelThatIsReached(Long id) {
        Account account = accounts.findById(id).orElseThrow();
        account.setLevel(account.getLevel() + 1);
    }

    @Transactional
    public void shareOfItself(Long id, double percent) {
        Account account = accounts.findById(id).orElseThrow();
        account.setPrice(account.getPrice() * (1 + percent / 100));
    }

    @Transactional
    public void bestScore(Long id, int score) {
        Account account = accounts.findById(id).orElseThrow();
        account.setCredits(Math.max(account.getCredits(), score));
    }

    @Transactional
    public void textThatGrows(Long id, String more) {
        Account account = accounts.findById(id).orElseThrow();
        account.rename(account.getName() + more);
    }

    public void onlyInMemory(Long id, int amount) {
        Account account = cache.get(id);
        account.setCredits(account.getCredits() - amount);
        cache.put(id, account);
    }

    public void rowOfACallerThatIsNotThere(Account account, int amount) {
        account.setCredits(account.getCredits() - amount);
        accounts.save(account);
    }

    public int onlyShown(Long id, int amount) {
        return accounts.findById(id).orElseThrow().getCredits() - amount;
    }
}
