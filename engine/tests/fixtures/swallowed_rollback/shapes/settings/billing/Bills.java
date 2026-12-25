package settings.billing;

import org.springframework.data.jpa.repository.JpaRepository;

public interface Bills extends JpaRepository<Bill, Long> {}
