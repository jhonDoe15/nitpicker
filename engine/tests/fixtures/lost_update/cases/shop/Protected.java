package shop;

import com.baomidou.mybatisplus.core.conditions.query.LambdaQueryWrapper;
import com.baomidou.mybatisplus.core.conditions.update.LambdaUpdateWrapper;
import jakarta.persistence.EntityManager;
import jakarta.persistence.LockModeType;
import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.stereotype.Service;
import org.springframework.transaction.PlatformTransactionManager;
import org.springframework.transaction.TransactionDefinition;
import org.springframework.transaction.annotation.Isolation;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.transaction.support.TransactionTemplate;

@Service
public class Protected {
    private final Accounts accounts;
    private final LockedAccounts lockedAccounts;
    private final EntityManager entities;
    private final JdbcTemplate jdbc;
    private final Quotas quotas;
    private final PlatformTransactionManager transactions;

    public Protected(
            Accounts accounts,
            LockedAccounts lockedAccounts,
            EntityManager entities,
            JdbcTemplate jdbc,
            Quotas quotas,
            PlatformTransactionManager transactions) {
        this.accounts = accounts;
        this.lockedAccounts = lockedAccounts;
        this.entities = entities;
        this.jdbc = jdbc;
        this.quotas = quotas;
        this.transactions = transactions;
    }

    @Transactional
    public void lockQuery(Long id, int amount) {
        Account account = accounts.findLocked(id).orElseThrow();
        account.setCredits(account.getCredits() - amount);
    }

    @Transactional
    public void lockOnTheRedeclaredFind(Long id, int amount) {
        Account account = lockedAccounts.findById(id).orElseThrow();
        account.setCredits(account.getCredits() - amount);
    }

    @Transactional
    public void sharedLockFailsTheSecond(Long id, int amount) {
        Account account = accounts.findShared(id).orElseThrow();
        account.setCredits(account.getCredits() - amount);
    }

    @Transactional
    public void nativeLock(Long id, int amount) {
        Account account = accounts.findForUpdate(id).orElseThrow();
        account.setCredits(account.getCredits() - amount);
    }

    @Transactional
    public void lockOfTheEntityManager(Long id, int amount) {
        Account account = entities.find(Account.class, id, LockModeType.PESSIMISTIC_WRITE);
        account.setCredits(account.getCredits() - amount);
    }

    @Transactional
    public void readAgainWithALock(Long id, int amount) {
        Account account = accounts.findById(id).orElseThrow();
        entities.refresh(account, LockModeType.PESSIMISTIC_WRITE);
        account.setCredits(account.getCredits() - amount);
    }

    @Transactional
    public void sqlLock(Long id, int amount) {
        int credits = jdbc.queryForObject("select credits from account where id = ? for update", Integer.class, id);
        jdbc.update("update account set credits = ? where id = ?", credits - amount, id);
    }

    @Transactional
    public void lockOfAMapper(Long id, int amount) {
        Quota quota = quotas.selectOne(new LambdaQueryWrapper<Quota>().eq(Quota::getId, id).last("for update"));
        quota.setCredits(quota.getCredits() - amount);
        quotas.updateById(quota);
    }

    public void lockQueryThatNeedsATransaction(Long id, int amount) {
        Account account = accounts.findLocked(id).orElseThrow();
        account.setCredits(account.getCredits() - amount);
        accounts.save(account);
    }

    @Transactional(isolation = Isolation.SERIALIZABLE)
    public void serializable(Long id, int amount) {
        Account account = accounts.findById(id).orElseThrow();
        account.setCredits(account.getCredits() - amount);
    }

    @Transactional(isolation = Isolation.REPEATABLE_READ)
    public void repeatableReadOnPostgres(Long id, int amount) {
        Account account = accounts.findById(id).orElseThrow();
        account.setCredits(account.getCredits() - amount);
    }

    public void serializableTemplate(Long id, int amount) {
        TransactionTemplate template = new TransactionTemplate(transactions);
        template.setIsolationLevel(TransactionDefinition.ISOLATION_SERIALIZABLE);
        template.executeWithoutResult(status -> {
            Account account = accounts.findById(id).orElseThrow();
            account.setCredits(account.getCredits() - amount);
        });
    }

    public void templateWithAnUnknownLevel(Long id, int amount, int level) {
        TransactionTemplate template = new TransactionTemplate(transactions);
        template.setIsolationLevel(level);
        template.executeWithoutResult(status -> {
            Account account = accounts.findById(id).orElseThrow();
            account.setCredits(account.getCredits() - amount);
        });
    }

    @Transactional
    public void ownWriteComesFirst(Long id, String name, int amount) {
        accounts.rename(id, name);
        int credits = accounts.creditsOf(id);
        accounts.putCredits(id, credits - amount);
    }

    @Transactional
    public void databaseSum(Long id, int amount) {
        if (accounts.creditsOf(id) < amount) {
            throw new IllegalStateException("Not enough credits");
        }
        accounts.takeCredits(id, amount);
    }

    public void databaseSumInSql(Long id, int amount) {
        jdbc.update("update account set credits = credits - ? where id = ?", amount, id);
    }

    public void databaseSumOfAMapper(Long id, int amount) {
        LambdaUpdateWrapper<Quota> change = new LambdaUpdateWrapper<Quota>().eq(Quota::getId, id);
        quotas.update(null, change.setSql("credits = credits - {0}", amount));
    }

    @Transactional
    public void oldNumberInTheCondition(Long id, int amount) {
        int credits = accounts.creditsOf(id);
        if (accounts.replaceCredits(id, credits - amount, credits) == 0) {
            throw new IllegalStateException("Try again");
        }
    }

    public void oldNumberInTheWrapper(Long id, int amount) {
        Quota quota = quotas.selectById(id);
        LambdaUpdateWrapper<Quota> change = new LambdaUpdateWrapper<Quota>().eq(Quota::getId, id);
        change.eq(Quota::getCredits, quota.getCredits()).set(Quota::getCredits, quota.getCredits() - amount);
        if (quotas.update(null, change) == 0) {
            throw new IllegalStateException("Try again");
        }
    }
}
