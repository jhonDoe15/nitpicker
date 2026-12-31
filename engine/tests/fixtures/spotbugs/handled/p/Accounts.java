package p;

import java.util.List;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PostMapping;

public class Accounts {
    @GetMapping
    public List<Admin> all() {
        return null;
    }

    @PostMapping
    public void save(Account[] accounts) {
    }

    @GetMapping
    public List<? extends Account> some() {
        return null;
    }

    public Account plain(Account account) {
        return account;
    }
}
