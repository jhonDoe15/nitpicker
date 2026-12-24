package bank;

import jakarta.persistence.Entity;
import jakarta.persistence.Id;
import jakarta.persistence.ManyToOne;

@Entity
public class Wallet {
    @Id
    private Long id;

    private String owner;
    private String kind;
    private int coins;
    private int bonus;
    private int visits;

    @ManyToOne
    private Wallet group;

    public Long getId() {
        return id;
    }

    public int getCoins() {
        return coins;
    }

    public void setCoins(int coins) {
        this.coins = coins;
    }

    public int getBonus() {
        return bonus;
    }

    public void setBonus(int bonus) {
        this.bonus = bonus;
    }

    public int getVisits() {
        return visits;
    }

    public void setVisits(int visits) {
        this.visits = visits;
    }

    public Wallet getGroup() {
        return group;
    }

    public int add(int amount) {
        return coins += amount;
    }
}
