package shop;

import org.apache.ibatis.annotations.Mapper;
import org.apache.ibatis.annotations.Param;
import org.apache.ibatis.annotations.Select;
import org.apache.ibatis.annotations.Update;

@Mapper
public interface QuotaSql {
    @Select("select credits from quota where id = #{id}")
    int creditsOf(@Param("id") Long id);

    @Update("update quota set credits = #{credits} where id = #{id}")
    int put(@Param("id") Long id, @Param("credits") int credits);

    @Update("update quota set credits = credits - #{amount} where id = #{id}")
    int take(@Param("id") Long id, @Param("amount") int amount);

    @Update("update quota set credits = #{credits} where id = #{id} and credits = #{old}")
    int replace(@Param("id") Long id, @Param("credits") int credits, @Param("old") int old);
}
