package mapped;

import org.apache.ibatis.annotations.Mapper;
import org.apache.ibatis.annotations.Param;
import org.apache.ibatis.annotations.Select;
import org.apache.ibatis.annotations.Update;

@Mapper
public interface Stocks {
    @Select("select * from stock where id = #{id}")
    Stock byId(Long id);

    @Update("update stock set amount = #{amount} where id = #{id}")
    int store(Stock stock);

    @Update("update stock set amount = #{stock.amount} where id = #{stock.id} and amount = #{old}")
    int replace(@Param("stock") Stock stock, @Param("old") int old);

    void lockInXml(Long id);
}
