package shop;

import java.util.Optional;
import org.springframework.data.repository.CrudRepository;

public interface Jobs extends CrudRepository<Job, String> {
    Optional<Job> findByJobId(String jobId);
}
