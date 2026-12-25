package honesty

import "testing"

func TestAppendedTable(t *testing.T) {
	cases := []Order{{Lines: []int{1}}}
	cases = append(cases, Order{})
	for _, order := range cases {
		if _, err := Total(order); err != nil {
			t.Fatal(err) // want conditional-assertion-in-test
		}
	}
}

func TestTableGivenAway(t *testing.T) {
	cases := map[string]Order{"one": {Lines: []int{1}}}
	prune(cases)
	for _, order := range cases {
		if _, err := Total(order); err != nil {
			t.Fatal(err) // want conditional-assertion-in-test
		}
	}
	pointed := []Order{{Lines: []int{1}}}
	shorten(&pointed)
	for _, order := range pointed {
		if _, err := Total(order); err != nil {
			t.Fatal(err) // want conditional-assertion-in-test
		}
	}
}

func prune(cases map[string]Order) {
	clear(cases)
}

func shorten(orders *[]Order) {
	*orders = (*orders)[1:]
}
