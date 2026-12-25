package shop;

import org.springframework.data.jpa.repository.JpaRepository;

public interface OldAccounts extends JpaRepository<OldAccount, Long> {}
