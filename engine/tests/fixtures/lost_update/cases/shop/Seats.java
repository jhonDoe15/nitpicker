package shop;

import org.springframework.data.jpa.repository.JpaRepository;

public interface Seats extends JpaRepository<Seat, Long> {}
