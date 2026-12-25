package shop;

import com.baomidou.mybatisplus.core.conditions.update.LambdaUpdateWrapper;
import jakarta.persistence.EntityManager;
import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

@Service
public class ReportedWrites {
    private final Accounts accounts;
    private final EntityManager entities;
    private final JdbcTemplate jdbc;
    private final Quotas quotas;
    private final Pages pages;

    public ReportedWrites(
            Accounts accounts,
            EntityManager entities,
            JdbcTemplate jdbc,
            Quotas quotas,
            Pages pages) {
        this.accounts = accounts;
        this.entities = entities;
        this.jdbc = jdbc;
        this.quotas = quotas;
        this.pages = pages;
    }

    @Transactional
    public void updateQueryWithTheFinishedNumber(Long id, int amount) {
        int credits = accounts.creditsOf(id);
        accounts.putCredits(id, credits - amount); // reported
    }

    @Transactional
    public void updateQueryThatOnlyChecksTheLimit(Long id, int amount) {
        int credits = accounts.creditsOf(id);
        if (accounts.putCreditsIfEnough(id, credits - amount, amount) == 0) { // reported
            throw new IllegalStateException("Not enough credits");
        }
    }

    @Transactional
    public void foundByTheEntityManager(Long id, int amount) {
        Account account = entities.find(Account.class, id);
        account.setCredits(account.getCredits() - amount); // reported
    }

    @Transactional
    public void mergedByTheEntityManager(Long id, int amount) {
        Account account = entities.find(Account.class, id);
        account.setCredits(account.getCredits() - amount); // reported
        entities.merge(account);
    }

    public void plainSql(Long id, int amount) {
        int credits = jdbc.queryForObject("select credits from account where id = ?", Integer.class, id);
        jdbc.update("update account set credits = ? where id = ?", credits - amount, id); // reported
    }

    @Transactional
    public void plainSqlInTransaction(Long id, int amount) {
        int credits = jdbc.queryForObject("select credits from account where id = ?", Integer.class, id);
        jdbc.update("update account set credits = ? where id = ?", credits - amount, id); // reported
    }

    public void rowOfAMapper(Long id, int amount) {
        Quota quota = quotas.selectById(id);
        if (quota.getCredits() < amount) {
            throw new IllegalStateException("Not enough credits");
        }
        quota.setCredits(quota.getCredits() - amount); // reported
        quotas.updateById(quota);
    }

    @Transactional
    public void rowOfAMapperInTransaction(Long id, int amount) {
        Quota quota = quotas.selectById(id);
        quota.setCredits(quota.getCredits() - amount); // reported
        quotas.updateById(quota);
    }

    public void wrapperOfAMapper(Long id, int amount) {
        Quota quota = quotas.selectById(id);
        LambdaUpdateWrapper<Quota> change = new LambdaUpdateWrapper<Quota>().eq(Quota::getId, id);
        quotas.update(null, change.set(Quota::getCredits, quota.getCredits() - amount)); // reported
    }

    public void document(Long id) {
        Page page = pages.findById(id).orElseThrow();
        page.setCredits(page.getCredits() + 1); // reported
        pages.save(page);
    }
}
