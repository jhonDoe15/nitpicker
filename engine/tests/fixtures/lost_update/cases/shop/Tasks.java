package shop;

import org.springframework.data.jpa.repository.JpaRepository;

public interface Tasks extends JpaRepository<Task, Long> {}
