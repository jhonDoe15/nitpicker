package demo;

import org.springframework.data.jpa.repository.Query;
import org.springframework.data.repository.query.Param;
import retrofit2.http.Path;

abstract class Declared<T extends Number> {
  abstract void move(int left, int top, int width, T height);

  protected abstract <K> K load(K key);

  native int openWindow(int left, int top, int width, int height);

  @Override
  public abstract boolean equals(Object other);

  interface Orders extends CrudRepository<Order, Long> {
    Order findFirstByNameAndAgeAndCityAndZip(String name, int age, String city, String zip);

    long countByNameAndAgeAndCityAndZip(String name, int age, String city, String zip);

    Order findOrder(String name, int age, String city, String zip);

    Order getByte(String name, int age, String city, String zip);

    @Query("select o from Order o where o.name = ?1")
    Order findByNameAndAgeAndCityAndZip(String name, int age, String city, String zip);

    @Query("select o from Order o where o.name = :name")
    Order named(@Param("name") String name, @Param("age") int age, @Param("city") String city, @Param("zip") String zip);

    default Order readByNameAndAgeAndCityAndZip(String name, int age, String city, String zip) {
      return null;
    }
  }

  interface Users extends BaseRepo {
    Order findByNameAndAgeAndCityAndZip(String name, int age, String city, String zip);
  }

  interface Finder extends Comparable<Finder> {
    Order findByNameAndAgeAndCityAndZip(String name, int age, String city, String zip);

    void fetch(@Path("id") String id, String city);
  }

  @interface Options {
    int limit() default 4;
  }
}
