package store

import (
	"sort"
	"strings"
)

const maxRunDiffItems = 50

// RunDiffItem is one finding fingerprint in a run-over-run diff.
type RunDiffItem struct {
	Key      string `json:"key"`
	Severity string `json:"severity"`
	Category string `json:"category"`
	Title    string `json:"title"`
	File     string `json:"file"`
}

// RunDiff compares a completed run's findings against the immediately
// preceding completed run for the same owner and source.
type RunDiff struct {
	PreviousRunID string        `json:"previous_run_id"`
	NewCount      int           `json:"new_count"`
	FixedCount    int           `json:"fixed_count"`
	OpenCount     int           `json:"open_count"`
	New           []RunDiffItem `json:"new,omitempty"`
	Fixed         []RunDiffItem `json:"fixed,omitempty"`
	StillOpen     []RunDiffItem `json:"still_open,omitempty"`
}

// ComputeRunDiff computes deterministic New, Fixed, and StillOpen sets
// between prev and curr findings using normalized (category, file, title)
// fingerprints.
func ComputeRunDiff(previousRunID string, prev, curr []Finding) *RunDiff {
	prevMap := make(map[string]RunDiffItem, len(prev))
	for _, f := range prev {
		item := toRunDiffItem(f)
		if _, exists := prevMap[item.Key]; !exists {
			prevMap[item.Key] = item
		}
	}
	currMap := make(map[string]RunDiffItem, len(curr))
	for _, f := range curr {
		item := toRunDiffItem(f)
		if _, exists := currMap[item.Key]; !exists {
			currMap[item.Key] = item
		}
	}

	diff := &RunDiff{PreviousRunID: previousRunID}
	for k, item := range currMap {
		if _, wasOpen := prevMap[k]; wasOpen {
			diff.StillOpen = append(diff.StillOpen, item)
		} else {
			diff.New = append(diff.New, item)
		}
	}
	for k, item := range prevMap {
		if _, stillOpen := currMap[k]; !stillOpen {
			diff.Fixed = append(diff.Fixed, item)
		}
	}

	sortDiffItems(diff.New)
	sortDiffItems(diff.Fixed)
	sortDiffItems(diff.StillOpen)

	diff.NewCount = len(diff.New)
	diff.FixedCount = len(diff.Fixed)
	diff.OpenCount = len(diff.StillOpen)

	if len(diff.New) > maxRunDiffItems {
		diff.New = diff.New[:maxRunDiffItems]
	}
	if len(diff.Fixed) > maxRunDiffItems {
		diff.Fixed = diff.Fixed[:maxRunDiffItems]
	}
	if len(diff.StillOpen) > maxRunDiffItems {
		diff.StillOpen = diff.StillOpen[:maxRunDiffItems]
	}
	return diff
}

// PreviousCompletedRun returns the most recent completed run for the
// same owner, SourceType, and normalized Source created before current.
func (m *Memory) PreviousCompletedRun(owner string, current Run) (Run, bool) {
	if m == nil || owner == "" || current.ID == "" {
		return Run{}, false
	}
	wantType := strings.ToLower(strings.TrimSpace(current.SourceType))
	wantSource := strings.ToLower(strings.TrimSpace(current.Source))
	if wantType == "" || wantSource == "" {
		return Run{}, false
	}

	var best Run
	found := false
	for _, r := range m.ListRuns(owner) {
		if r.ID == current.ID || r.Status != StatusDone {
			continue
		}
		if strings.ToLower(strings.TrimSpace(r.SourceType)) != wantType {
			continue
		}
		if strings.ToLower(strings.TrimSpace(r.Source)) != wantSource {
			continue
		}
		if r.CreatedAt.After(current.CreatedAt) {
			continue
		}
		if r.CreatedAt.Equal(current.CreatedAt) && r.ID >= current.ID {
			continue
		}
		if !found || r.CreatedAt.After(best.CreatedAt) || (r.CreatedAt.Equal(best.CreatedAt) && r.ID > best.ID) {
			best = r
			found = true
		}
	}
	return best, found
}

func toRunDiffItem(f Finding) RunDiffItem {
	cat := strings.ToLower(strings.TrimSpace(f.Category))
	file := strings.ToLower(strings.TrimSpace(f.File))
	title := strings.Join(strings.Fields(strings.ToLower(strings.TrimSpace(f.Title))), " ")
	key := cat + "|" + file + "|" + title
	return RunDiffItem{
		Key:      key,
		Severity: strings.ToLower(strings.TrimSpace(f.Severity)),
		Category: f.Category,
		Title:    f.Title,
		File:     f.File,
	}
}

func sortDiffItems(items []RunDiffItem) {
	sort.Slice(items, func(i, j int) bool {
		ri, rj := diffSeverityRank(items[i].Severity), diffSeverityRank(items[j].Severity)
		if ri != rj {
			return ri > rj
		}
		if items[i].Title != items[j].Title {
			return items[i].Title < items[j].Title
		}
		return items[i].Key < items[j].Key
	})
}

func diffSeverityRank(s string) int {
	switch s {
	case "critical":
		return 5
	case "high":
		return 4
	case "medium", "med":
		return 3
	case "low":
		return 2
	case "info", "informational":
		return 1
	default:
		return 0
	}
}
