package transfer;

import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Isolation;
import org.springframework.transaction.annotation.Transactional;

@Service
public class Transfers {
    private final JdbcTemplate jdbc;

    public Transfers(JdbcTemplate jdbc) {
        this.jdbc = jdbc;
    }

    public void noTransaction(Long id, int amount) {
        int credits = jdbc.queryForObject("select credits from account where id = ?", Integer.class, id);
        jdbc.update("update account set credits = ? where id = ?", credits - amount, id);
    }

    @Transactional
    public void defaultLevel(Long id, int amount) {
        int credits = jdbc.queryForObject("select credits from account where id = ?", Integer.class, id);
        jdbc.update("update account set credits = ? where id = ?", credits - amount, id);
    }

    @Transactional(isolation = Isolation.READ_COMMITTED)
    public void readCommitted(Long id, int amount) {
        int credits = jdbc.queryForObject("select credits from account where id = ?", Integer.class, id);
        jdbc.update("update account set credits = ? where id = ?", credits - amount, id);
    }

    @Transactional(isolation = Isolation.REPEATABLE_READ)
    public void repeatableRead(Long id, int amount) {
        int credits = jdbc.queryForObject("select credits from account where id = ?", Integer.class, id);
        jdbc.update("update account set credits = ? where id = ?", credits - amount, id);
    }

    @Transactional(isolation = Isolation.SERIALIZABLE)
    public void serializable(Long id, int amount) {
        int credits = jdbc.queryForObject("select credits from account where id = ?", Integer.class, id);
        jdbc.update("update account set credits = ? where id = ?", credits - amount, id);
    }
}
