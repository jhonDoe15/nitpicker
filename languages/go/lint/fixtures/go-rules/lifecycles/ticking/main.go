package main

import (
	"os"
	"sync"
	"time"
)

type samples struct {
	mutex sync.Mutex
	seen  map[time.Time]int // want map-only-grows
}

func (s *samples) take(at time.Time) {
	s.mutex.Lock()
	defer s.mutex.Unlock()
	s.seen[at] = os.Getpid()
}

func main() {
	state := &samples{seen: map[time.Time]int{}}
	ticker := time.NewTicker(time.Second)
	defer ticker.Stop()
	for at := range ticker.C {
		state.take(at)
	}
}
