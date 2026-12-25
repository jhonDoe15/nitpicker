package events;

import org.springframework.data.jpa.repository.JpaRepository;

public interface Meters extends JpaRepository<Meter, Long> {}
