package p;

import org.springframework.data.jpa.repository.Modifying;
import org.springframework.data.jpa.repository.Query;
import org.springframework.data.repository.CrudRepository;

interface Owners extends CrudRepository<Owner, Long> {
  @Modifying
  void deleteByOwner(String owner);

  @Modifying
  void removeAllByState(String state);

  @Modifying
  @Query("delete from Owner o where o.name = :name")
  void deleteByName(String name);

  @Modifying
  @Query("update Owner o set o.state = 'X'")
  int claim();
}
