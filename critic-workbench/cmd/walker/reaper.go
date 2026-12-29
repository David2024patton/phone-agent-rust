package main

import (
	"os"
	"os/signal"
	"syscall"
	"time"

	"criticworkbench/internal/diag"
)

// Orphan reaping: the companion discipline to the process
// group kill in main.go. The group kill stops a timed-out
// browser's whole tree, but a tree's grandchildren can
// outlive their parents, and the kernel then reparents them
// to this process, because the walker is PID 1 in its
// container. When those orphans later die, nobody waits on
// them, so they linger as defunct (zombie) entries forever:
// about 17 after a single live walk in production
// (2026-10-30). Zombies hold no CPU and no memory, but the
// process table grows without bound and stops being a
// readable health signal. A process that is PID 1 and spawns
// children must also reap strangers' children. That is this
// file.

// reapDelay is how long the reaper waits after a SIGCHLD
// before it drains. It is the safety margin described on
// drainZombies: wide enough that a direct child's own waiter
// always wins the handoff of its exit status, short enough
// that zombies never sit around.
const reapDelay = 100 * time.Millisecond

// startReaper installs the orphan reaper: a goroutine that
// wakes on SIGCHLD and drains dead children. Call it once,
// from main, before the HTTP server starts, so the boot
// probe's descendants are covered as well as the walks'.
func startReaper(log *diag.Logger) {
	if log == nil {
		log = diag.Discard(module)
	}
	ch := make(chan os.Signal, 32)
	signal.Notify(ch, syscall.SIGCHLD)
	go func() {
		for range ch {
			time.Sleep(reapDelay)
			if n := drainZombies(); n > 0 {
				log.Info(module, "orphans_reaped", "reaped orphaned processes the kernel reparented to the walker", "count", n)
			}
		}
	}()
	log.Info(module, "reaper_armed", "orphan reaper armed: SIGCHLD wakes a delayed drain of reparented zombies", "delay", reapDelay.String())
}

// drainZombies reaps every already-dead child of this process
// and reports how many. WNOHANG keeps it non-blocking: it
// collects only the dead, never waits for the living, and
// never touches a running process. The loop ends when a call
// finds nothing more (pid 0) or there are no children at all
// (ECHILD). Any miss, such as an interrupted call, is covered
// by the next signal-driven pass, because every pass drains
// exhaustively rather than reaping one zombie per signal.
//
// Why this does not steal the walker's own children: every
// Chromium invocation is waited by the code that started it
// (cmd.Run and CombinedOutput in runChromium, dumpTitle, and
// checkChromium), and that waiter is already blocked in
// wait4 for the child's own PID before the child can exit, so
// the kernel hands the exit status to its real waiter within
// a scheduling instant of the death. The reaper waits out
// reapDelay after the signal before its first Wait4(-1), so
// by drain time the only zombies left are ones nobody is
// waiting on: precisely the orphans reparented to PID 1. The
// race is not impossible in principle, only descheduled past
// the delay; if a waiter ever did lose a child this way, its
// Wait would report "no child processes" instead of the exit
// status, and the walk paths surface that as a typed chromium
// failure, never a silent success.
// TestCaptureFlowsKeepExitStatusWithReaperArmed hammers the
// interleaving to keep the margin honest.
func drainZombies() int {
	reaped := 0
	for {
		pid, err := syscall.Wait4(-1, nil, syscall.WNOHANG, nil)
		if err != nil || pid <= 0 {
			return reaped
		}
		reaped++
	}
}
