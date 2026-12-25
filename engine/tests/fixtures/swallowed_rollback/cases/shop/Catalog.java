package shop;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Optional;
import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.scheduling.annotation.Async;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Propagation;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.web.client.RestTemplate;

/** The methods that take part in the caller's transaction, or do not. */
@Service
public class Catalog {
    private final Items items;
    private final JdbcTemplate jdbc;
    private final RestTemplate http;

    public Catalog(Items items, JdbcTemplate jdbc, RestTemplate http) {
        this.items = items;
        this.jdbc = jdbc;
        this.http = http;
    }

    @Transactional
    public void add(Item item) {
        if (item.getPrice() < 0) {
            throw new InvalidItem(item.getCode());
        }
        items.save(item);
    }

    @Transactional
    public void check(Item item) {
        if (item.getPrice() < 0) {
            throw new InvalidItem(item.getCode());
        }
    }

    @Transactional(readOnly = true)
    public Item require(String code) {
        return items.findByCode(code).orElseThrow(() -> new InvalidItem(code));
    }

    @Transactional(readOnly = true)
    public Optional<Item> find(String code) {
        return items.findByCode(code);
    }

    @Transactional(readOnly = true)
    public Integer price(String code) {
        return jdbc.queryForObject("select price from item where code = ?", Integer.class, code);
    }

    @Transactional
    public void insertRow(Item item) {
        jdbc.update("insert into item (code, price) values (?, ?)", item.getCode(), item.getPrice());
    }

    @Transactional
    public void announce(Item item) {
        http.postForLocation("http://localhost:1/announcements", item.getCode());
    }

    @Transactional(propagation = Propagation.SUPPORTS)
    public void checkSupporting(Item item) {
        check(item);
    }

    @Transactional(propagation = Propagation.MANDATORY)
    public void addWithin(Item item) {
        items.save(item);
    }

    @Transactional(rollbackFor = Exception.class)
    public String readStrictly(Path file) throws IOException {
        return Files.readString(file);
    }

    @Transactional
    public String read(Path file) throws IOException {
        return Files.readString(file);
    }

    @Transactional(noRollbackFor = InvalidItem.class)
    public void checkSoftly(Item item) {
        if (item.getPrice() < 0) {
            throw new InvalidItem(item.getCode());
        }
    }

    @Transactional(noRollbackFor = Exception.class)
    public void addSoftly(Item item) {
        items.save(item);
    }

    @Transactional(propagation = Propagation.REQUIRES_NEW)
    public void addApart(Item item) {
        items.saveAndFlush(item);
    }

    @Transactional(propagation = Propagation.NESTED)
    public void addNested(Item item) {
        items.saveAndFlush(item);
    }

    @Transactional(propagation = Propagation.NOT_SUPPORTED)
    public void addOutside(Item item) {
        items.save(item);
    }

    public void checkPlainly(Item item) {
        if (item.getPrice() < 0) {
            throw new InvalidItem(item.getCode());
        }
    }

    public void addPlainly(Item item) {
        items.save(item);
    }

    @Transactional
    public final void checkFinally(Item item) {
        if (item.getPrice() < 0) {
            throw new InvalidItem(item.getCode());
        }
    }

    @Async
    @Transactional
    public void addLater(Item item) {
        items.save(item);
    }
}
