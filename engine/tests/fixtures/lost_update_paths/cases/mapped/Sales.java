package mapped;

import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

@Service
public class Sales {
    private static final String READ = "select amount from stock where id = ?";
    private static final String WRITE = "update stock set amount = ? where id = ?";

    private final Stocks stocks;
    private final JdbcTemplate jdbc;

    public Sales(Stocks stocks, JdbcTemplate jdbc) {
        this.stocks = stocks;
        this.jdbc = jdbc;
    }

    public void wholeRow(Long id, int count) {
        Stock stock = stocks.byId(id);
        stock.setAmount(stock.getAmount() - count); // reported
        stocks.store(stock);
    }

    public void textsInConstants(Long id, int count) {
        int amount = jdbc.queryForObject(READ, Integer.class, id);
        jdbc.update(WRITE, amount - count, id); // reported
    }

    public void anotherRow(Long id, Long other, int count) {
        int amount = jdbc.queryForObject(READ, Integer.class, id);
        jdbc.update(WRITE, amount - count, other);
    }

    public void oldNumberCompared(Long id, int count) {
        Stock stock = stocks.byId(id);
        int old = stock.getAmount();
        stock.setAmount(old - count);
        stocks.replace(stock, old);
    }

    @Transactional
    public void lockedInXml(Long id, int count) {
        stocks.lockInXml(id);
        Stock stock = stocks.byId(id);
        stock.setAmount(stock.getAmount() - count);
        stocks.store(stock);
    }
}
