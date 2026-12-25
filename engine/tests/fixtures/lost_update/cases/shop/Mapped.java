package shop;

import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

@Service
public class Mapped {
    private final QuotaSql sql;
    private final Quotas quotas;
    private final Pages pages;

    public Mapped(QuotaSql sql, Quotas quotas, Pages pages) {
        this.sql = sql;
        this.quotas = quotas;
        this.pages = pages;
    }

    public void finishedNumber(Long id, int amount) {
        sql.put(id, sql.creditsOf(id) - amount); // reported
    }

    public void sumInTheStatement(Long id, int amount) {
        if (sql.creditsOf(id) >= amount) {
            sql.take(id, amount);
        }
    }

    public void oldNumberCompared(Long id, int amount) {
        int old = sql.creditsOf(id);
        if (sql.replace(id, old - amount, old) == 0) {
            throw new IllegalStateException("Try again");
        }
    }

    public void rowWithOnlyTheChange(Long id, int amount) {
        Quota old = quotas.selectById(id);
        Quota change = new Quota();
        change.setId(id);
        change.setCredits(old.getCredits() - amount); // reported
        quotas.updateById(change);
    }

    @Transactional
    public void documentInATransaction(Long id) {
        Page page = pages.findById(id).orElseThrow();
        page.setCredits(page.getCredits() + 1);
        pages.save(page);
    }
}
