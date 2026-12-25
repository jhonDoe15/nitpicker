package main

import (
	"os"
	"sync"
	"time"
)

type polled struct {
	mutex sync.Mutex
	seen  map[string]time.Time // want map-only-grows
}

func (p *polled) mark(name string) {
	p.mutex.Lock()
	defer p.mutex.Unlock()
	p.seen[name] = time.Now()
}

func main() {
	state := &polled{seen: map[string]time.Time{}}
	for {
		entries, err := os.ReadDir(".")
		if err != nil {
			panic(err)
		}
		for _, entry := range entries {
			state.mark(entry.Name())
		}
	}
}
