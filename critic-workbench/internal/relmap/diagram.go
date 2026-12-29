package relmap

import (
	"fmt"
	"path"
	"sort"
	"strings"
)

const maxDiagramEdges = 80

// DiagramStats summarizes the rendered relationship diagram for diag
// logging and run tracking.
type DiagramStats struct {
	Files     int
	Edges     int
	Routes    int
	Tables    int
	Orphans   int
	Truncated bool
	Bytes     int
}

// RenderDiagram renders a deterministic Markdown relationship
// diagram and wiring census for a repo's RelMap. Every repo run
// receives this block so the panel and human readers can verify
// module links, routes, DB tables, and unlinked files at a glance.
func RenderDiagram(m *RelMap, repoName string) string {
	out, _ := RenderDiagramWithStats(m, repoName)
	return out
}

// RenderDiagramWithStats is RenderDiagram plus its summary counts.
func RenderDiagramWithStats(m *RelMap, repoName string) (string, DiagramStats) {
	if m == nil {
		return "", DiagramStats{}
	}
	var b strings.Builder
	b.WriteString("\n\n===== RELATIONSHIP DIAGRAM =====\n")
	if repoName != "" {
		fmt.Fprintf(&b, "Repo: %s\n", repoName)
	}

	routeSet := make(map[string]bool)
	tableSet := make(map[string]bool)
	inDegree := make(map[string]int, len(m.Files))
	outDegree := make(map[string]int, len(m.Files))

	for _, f := range m.Files {
		for _, r := range f.Routes {
			routeSet[r] = true
		}
		for _, t := range f.Tables {
			tableSet[t] = true
		}
	}
	for _, e := range m.Resolved {
		outDegree[e.From]++
		inDegree[e.To]++
	}

	fmt.Fprintf(&b, "Census: %d files, %d resolved import edges, %d route literals, %d SQL table references",
		len(m.Files), len(m.Resolved), len(routeSet), len(tableSet))
	if m.Truncated {
		b.WriteString(" (truncated at cap)")
	}
	b.WriteString(".\n")

	if len(m.Resolved) > 0 {
		b.WriteString("\n```mermaid\nflowchart LR\n")
		limit := len(m.Resolved)
		if limit > maxDiagramEdges {
			limit = maxDiagramEdges
		}
		nodeIDs := make(map[string]string)
		idFor := func(label string) string {
			if id, ok := nodeIDs[label]; ok {
				return id
			}
			id := fmt.Sprintf("N%d", len(nodeIDs)+1)
			nodeIDs[label] = id
			return id
		}
		for i := 0; i < limit; i++ {
			e := m.Resolved[i]
			fromID := idFor(e.From)
			toID := idFor(e.To)
			fmt.Fprintf(&b, "  %s[\"%s\"] --> %s[\"%s\"]\n", fromID, sanitizeMermaid(e.From), toID, sanitizeMermaid(e.To))
		}
		if len(m.Resolved) > maxDiagramEdges {
			fmt.Fprintf(&b, "  %% ... %d more edges omitted\n", len(m.Resolved)-maxDiagramEdges)
		}
		b.WriteString("```\n")
	}

	var orphans []string
	for _, f := range m.Files {
		if !isCodeExt(f.Path) {
			continue
		}
		dir := path.Dir(f.Path) + "/"
		if outDegree[f.Path] == 0 && inDegree[f.Path] == 0 && inDegree[dir] == 0 {
			orphans = append(orphans, f.Path)
		}
	}
	if len(orphans) > 0 {
		sort.Strings(orphans)
		capOrphans := len(orphans)
		if capOrphans > 30 {
			capOrphans = 30
		}
		fmt.Fprintf(&b, "\nUnlinked code files (0 incoming and 0 outgoing resolved edges, showing %d of %d):\n", capOrphans, len(orphans))
		for i := 0; i < capOrphans; i++ {
			b.WriteString("- " + orphans[i] + "\n")
		}
	}

	out := b.String()
	stats := DiagramStats{
		Files:     len(m.Files),
		Edges:     len(m.Resolved),
		Routes:    len(routeSet),
		Tables:    len(tableSet),
		Orphans:   len(orphans),
		Truncated: m.Truncated,
		Bytes:     len(out),
	}
	return out, stats
}

// FileLinkHeader returns a compact link summary for a single file
// (its resolved imports, reverse importers, routes, and DB tables)
// so a per-file critic call can verify cross-file wiring without
// loading the whole repository.
func FileLinkHeader(m *RelMap, filePath string) string {
	if m == nil || filePath == "" {
		return ""
	}
	var imports, importedBy []string
	dir := path.Dir(filePath) + "/"
	for _, e := range m.Resolved {
		if e.From == filePath {
			imports = append(imports, e.To)
		}
		if e.To == filePath || e.To == dir {
			importedBy = append(importedBy, e.From)
		}
	}
	var routes, tables []string
	for _, f := range m.Files {
		if f.Path == filePath {
			routes = f.Routes
			tables = f.Tables
			break
		}
	}
	if len(imports) == 0 && len(importedBy) == 0 && len(routes) == 0 && len(tables) == 0 {
		return ""
	}
	var b strings.Builder
	fmt.Fprintf(&b, "RELATIONS FOR %s:\n", filePath)
	if len(imports) > 0 {
		b.WriteString("- Imports: " + strings.Join(imports, ", ") + "\n")
	}
	if len(importedBy) > 0 {
		b.WriteString("- Imported by: " + strings.Join(importedBy, ", ") + "\n")
	}
	if len(routes) > 0 {
		b.WriteString("- Routes: " + strings.Join(routes, ", ") + "\n")
	}
	if len(tables) > 0 {
		b.WriteString("- Tables: " + strings.Join(tables, ", ") + "\n")
	}
	return b.String()
}

func sanitizeMermaid(s string) string {
	s = strings.ReplaceAll(s, `"`, `'`)
	return s
}

func isCodeExt(p string) bool {
	switch strings.ToLower(path.Ext(p)) {
	case ".go", ".rs", ".py", ".ts", ".tsx", ".js", ".jsx", ".dart", ".java", ".kt", ".cs", ".php", ".rb":
		return true
	default:
		return false
	}
}
