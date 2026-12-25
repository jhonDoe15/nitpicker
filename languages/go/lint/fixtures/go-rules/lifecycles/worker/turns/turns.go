// Package turns gives work out for as long as it runs.
package turns

import (
	"os"
	"time"
)

func Run(handle func(string)) {
	for len(os.Args) > 0 {
		handle(os.Args[0])
		time.Sleep(time.Second)
	}
}
