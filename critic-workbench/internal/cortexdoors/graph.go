package cortexdoors

// graph_api.go serves GET /api/cortex/graph: the data endpoint
// behind the brain map, the graph view of Cortex (David asked for
// the map on 2026-10-29; the store has carried the graph all
// along, only the view was missing).
//
// V2 (2026-10-30, the liquid candy rebuild) widens the map from
// one caller to every contributor, because the map is a shared
// brain, not a private one: David in one hemisphere, Chris in the
// other, and any future contributor with their own hub. The
// response now carries three layers plus the people directory:
//
//   - PERSON hubs: one node per contributor (type "person"),
//     built from the people directory (people_api.go), so the
//     client draws photo or initials hubs from the same data.
//   - SOURCE SKELETON: one node per promoted source for EVERY
//     contributor, grouped from the promoted chunk store (table
//     ccw_cortex_chunk) by owner and source, carrying the chunk
//     count and NO chunk text. Cross-owner material appears at
//     this layer only: a title and a count, never content.
//   - CHUNK DETAIL: chunk nodes only under the caller's own
//     sources and sources tagged shared, built from the caller's
//     owner-checked search exactly as v1 built the whole graph.
//
// Owner safety is still by construction, not filtering after the
// fact. The search layer never reads the upstream nodes array
// (those nodes have no verified owner model; cortex_api.go drops
// them at the proxy, audit 2026-10-29 finding 5 remainder). It
// runs the caller's own search through searchCortexRaw, which
// re-checks every chunk against the caller's owner inside the
// client, and the builder re-checks each decoded chunk's owner
// once more. The skeleton layer is safe differently: its decode
// probe has no text field at all, so promoted chunk text cannot
// reach this handler, let alone the wire.
//
// Edges: "owns" runs person to source, "contains" runs source to
// chunk, and "related" runs chunk to chunk only when link data is
// actually present on a chunk (a related or links array); absent
// data means no related edges, never invented ones. A source
// tagged shared is owned by every person hub, matching how shared
// documents sit on the bridge between hemispheres. Every chunk
// node carries its trust state, and a source touched by the
// search layer rolls up the weakest trust among its shown chunks,
// so unverified material is never dressed up (PLAN S11).
//
// Node cap: configuration, never a buried constant that matters.
// CRITIC_GRAPH_MAX_NODES overrides the default of 200 through the
// CRITIC_ env prefix, the same interim pattern ratelimit.go uses.
// Person hubs are the frame of the map and are never cut; sources
// and chunks fill the remaining budget in order, and when the cap
// cuts anything the response says so with truncated: true.
//
// Auth first, like every workbench route. Upstream Cortex failure
// is a 502 with a diag refusal, never a fake empty graph; the
// directory and skeleton reads degrade independently (logged, and
// treated as empty) because a map with the caller's own graph is
// worth more than no map. An honest empty result set returns 200
// with the person hubs alone and count 0.

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"strings"

	"criticworkbench/internal/acctdoors"
	"criticworkbench/internal/cortexclient"
	"criticworkbench/internal/ingest"
	"criticworkbench/internal/limit"
	"criticworkbench/internal/persist"
	"criticworkbench/internal/webapi"
)

// defaultGraphMaxNodes bounds one graph response when
// CRITIC_GRAPH_MAX_NODES is unset. 200 keeps a phone screen map
// readable while covering a normal search result set whole.
const defaultGraphMaxNodes = 200

// sharedOwnerTag is the S11 owner tag that marks material shared
// between contributors rather than owned by one person.
const sharedOwnerTag = "shared"

// GraphNode is one node in the brain map wire shape the Flutter
// client builds against: {id, type, label, trust} plus, in v2,
// owner on person and source nodes and count on source nodes.
// Trust is empty where the concept does not apply (persons, and
// skeleton sources no search chunk has touched).
type GraphNode struct {
	ID    string `json:"id"`
	Type  string `json:"type"`
	Label string `json:"label"`
	Trust string `json:"trust"`
	Owner string `json:"owner,omitempty"`
	Count int    `json:"count,omitempty"`
}

// GraphEdge is one edge in the wire shape: {from, to, kind}.
// Kinds shipped: "owns" (person to source), "contains" (source
// to chunk), and "related" (chunk to chunk, only from link data
// present on the chunks themselves).
type GraphEdge struct {
	From string `json:"from"`
	To   string `json:"to"`
	Kind string `json:"kind"`
}

// graphChunk is the decode probe over one owner-checked search
// chunk. Only the fields the graph is built from are decoded;
// the rest of the chunk (its full text beyond the label excerpt,
// its whole passport) stays on the search endpoint, untouched.
// The Related and Links probes exist so cross links can be drawn
// when the data carries them; today it does not, and the builder
// then emits no related edges rather than inventing any.
type graphChunk struct {
	ID       string   `json:"id"`
	NodeID   string   `json:"node_id"`
	Owner    string   `json:"owner"`
	Text     string   `json:"text"`
	Heading  string   `json:"heading"`
	Trust    string   `json:"trust"`
	Source   string   `json:"source"`
	Related  []string `json:"related"`
	Links    []string `json:"links"`
	Passport struct {
		Corpus string `json:"corpus"`
		Path   string `json:"path"`
		Tags   struct {
			Owner string `json:"owner"`
			Trust string `json:"trust"`
		} `json:"tags"`
	} `json:"passport"`
}

// PromotedSourceGroup is one skeleton source: every promoted
// chunk of one owner under one flattened source key, counted.
// Groups are all the graph ever learns about other contributors'
// promoted material.
type PromotedSourceGroup struct {
	Owner  string // effective owner: the record owner, or "shared" when tagged shared
	Key    string // flattened source key, corpus plus path
	Label  string
	Count  int
	Shared bool
}

// PromotedChunkProbe is the decode shape for one promoted chunk
// record in ccw_cortex_chunk. There is deliberately no Text
// field: the skeleton groups identity and counts only, so chunk
// text is never decoded here and cannot leak into the graph.
type PromotedChunkProbe struct {
	ChunkID  string `json:"chunk_id"`
	Owner    string `json:"owner"`
	Source   string `json:"source"`
	Passport struct {
		Corpus string `json:"corpus"`
		Path   string `json:"path"`
	} `json:"passport"`
	Tags struct {
		Owner string `json:"owner"`
	} `json:"tags"`
}

// graphPromotedSource is the promoted-skeleton read seam, a
// package variable in the buildGatePromoter pattern so tests
// substitute fake groups without a database. The production read
// groups the whole ccw_cortex_chunk table; records decode through
// PromotedChunkProbe, which carries no text. Known limit, stated
// plainly: the client's GetAll caps a table response at 8 MiB and
// promoted records carry their text in the stored body, so at
// corpus scale this read needs the paged treatment the upload
// store already got; at demo scale it is exact.
var GraphPromotedSource = func(s *Service) ([]PromotedSourceGroup, error) {
	client, err := s.host.DirectoryClient()
	if err != nil {
		if errors.Is(err, s.host.ErrPeopleNoStore()) {
			return nil, nil
		}
		return nil, err
	}
	raws, err := client.GetAll(context.Background(), ingest.TableCortexChunk)
	if err != nil {
		return nil, fmt.Errorf("graph: read promoted chunks: %w", err)
	}
	recs, err := persist.Decode[PromotedChunkProbe](raws)
	if err != nil {
		return nil, fmt.Errorf("graph: decode promoted chunks: %w", err)
	}
	return GroupPromotedChunks(recs), nil
}

// GroupPromotedChunks folds promoted chunk records into skeleton
// groups in first-seen order. A record tagged shared groups under
// the shared owner regardless of who promoted it; a record with
// no owner and no source identity is skipped, because a skeleton
// node nobody owns and nothing names would be a lie on the map.
func GroupPromotedChunks(recs []PromotedChunkProbe) []PromotedSourceGroup {
	var groups []PromotedSourceGroup
	index := map[string]int{}
	for _, rec := range recs {
		probe := graphChunk{
			Source: rec.Source,
		}
		probe.Passport.Corpus = rec.Passport.Corpus
		probe.Passport.Path = rec.Passport.Path
		key := graphSourceKey(probe)
		owner := strings.TrimSpace(rec.Owner)
		shared := strings.TrimSpace(rec.Tags.Owner) == sharedOwnerTag || owner == sharedOwnerTag
		if shared {
			owner = sharedOwnerTag
		}
		if owner == "" || key == "unknown" {
			continue
		}
		gk := owner + "\x00" + key
		if pos, ok := index[gk]; ok {
			groups[pos].Count++
			continue
		}
		index[gk] = len(groups)
		groups = append(groups, PromotedSourceGroup{
			Owner:  owner,
			Key:    key,
			Label:  graphSourceLabel(probe, key),
			Count:  1,
			Shared: shared,
		})
	}
	return groups
}

// graphMaxNodes resolves the node cap from the environment over
// the documented default.
func graphMaxNodes() int {
	return limit.EnvIntOr("CRITIC_GRAPH_MAX_NODES", defaultGraphMaxNodes)
}

func (s *Service) HandleCortexGraph(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		s.host.Log().Refuse("api", "cortex_graph_auth_refused", "cortex graph refused: not authenticated", "error", err.Error())
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	q := strings.TrimSpace(r.URL.Query().Get("q"))
	if q == "" {
		s.host.Log().Refuse("api", "cortex_graph_refused", "cortex graph refused: empty query", "owner", string(user.Owner))
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "q is required")
		return
	}
	owner := string(user.Owner)

	// The directory frames the map. Its failure degrades to the
	// caller alone rather than failing the graph: the caller's
	// own search layer below keeps the 502 discipline that
	// matters, upstream Cortex.
	people, perr := s.host.BuildPeople(user)
	if perr != nil {
		s.host.Log().Warn("api", "cortex_graph_people_degraded", "people directory failed; the graph carries the caller alone", "owner", owner, "error", perr.Error())
		people = []acctdoors.PersonEntry{acctdoors.PersonEntryFor(user, acctdoors.Profile{})}
	}
	// The skeleton likewise: a failed promoted-store read leaves
	// the search graph standing on its own, logged, not hidden.
	groups, gerr := GraphPromotedSource(s)
	if gerr != nil {
		s.host.Log().Warn("api", "cortex_graph_skeleton_degraded", "promoted chunk skeleton could not be read; the graph is search-only this request", "owner", owner, "error", gerr.Error())
		groups = nil
	}

	res, err := s.SearchCortexRaw(r.Context(), owner, q)
	if err != nil && errors.Is(err, cortexclient.ErrUnknownOwner) {
		// A member with no Cortex presence yet gets the people
		// graph with zero chunk nodes, not an error page: the map
		// is the directory first, and an empty branch is a true
		// statement about their Cortex today. The search endpoint
		// keeps the honest failure; only the graph degrades, and
		// it says so in the log.
		s.host.Log().Warn("api", "cortex_graph_owner_unknown", "owner has no Cortex presence yet; the graph carries people and promoted sources only", "owner", owner)
		res = SearchResult{Chunks: json.RawMessage(`[]`), Count: 0}
		err = nil
	}
	if err != nil {
		s.host.Log().Refuse("api", "cortex_graph_failed", "cortex graph failed upstream", "owner", owner, "error", err.Error())
		status := http.StatusBadGateway
		if errors.Is(err, cortexclient.ErrOwnerRequired) {
			status = http.StatusBadRequest
		}
		// The wire gets the failure category only, same as the
		// search door: the real error stays in the diag refusal
		// above (Lane 7 gate fix round 1: this path and the
		// decode path below were the two cortex doors left on
		// the old string-error shape).
		webapi.WriteAPIErrorFields(w, status, "", "cortex graph failed", map[string]any{
			"detail": FailureCategory(err),
		})
		return
	}
	var chunks []graphChunk
	if err := json.Unmarshal(res.Chunks, &chunks); err != nil {
		s.host.Log().Refuse("api", "cortex_graph_failed", "cortex graph failed: chunks did not decode", "owner", owner, "error", err.Error())
		webapi.WriteAPIErrorFields(w, http.StatusBadGateway, "", "cortex graph failed", map[string]any{
			"detail": FailureCategory(fmt.Errorf("cortex graph: decode chunks: %w", err)),
		})
		return
	}
	limit := graphMaxNodes()
	nodes, edges, included, truncated := buildGraph(owner, people, groups, chunks, limit)
	if truncated {
		s.host.Log().Info("api", "cortex_graph_truncated", "cortex graph hit the node cap; response is flagged truncated",
			"owner", owner, "limit", limit, "chunks", len(chunks), "included", included)
	}
	// Count mirrors the search endpoint: the number of chunks the
	// search returned after the owner re-check, so an honest empty
	// result set reports count 0 even though the person hubs are
	// always present.
	webapi.WriteJSON(w, http.StatusOK, map[string]any{
		"query":     q,
		"owner":     owner,
		"count":     res.Count,
		"truncated": truncated,
		"people":    people,
		"nodes":     nodes,
		"edges":     edges,
	})
}

// buildGraph assembles the v2 graph in three layers (see the file
// header): person hubs for every contributor, skeleton sources
// for every contributor's promoted material, then chunk detail
// under the caller's own and shared sources. Person hubs are the
// frame and are never cut by the cap; sources and chunks then
// fill the remaining budget in order. It returns the nodes, the
// edges, how many search chunks were included, and whether the
// cap cut anything.
func buildGraph(caller string, people []acctdoors.PersonEntry, groups []PromotedSourceGroup, chunks []graphChunk, limit int) ([]GraphNode, []GraphEdge, int, bool) {
	if limit < 1 {
		limit = defaultGraphMaxNodes
	}
	nodes := []GraphNode{}
	edges := []GraphEdge{}
	nodePos := map[string]int{}
	personIDs := []string{} // in insertion order, for shared owns edges
	truncated := false

	addNode := func(n GraphNode) {
		nodePos[n.ID] = len(nodes)
		nodes = append(nodes, n)
	}
	ensurePerson := func(owner, label string) string {
		id := "person:" + owner
		if _, ok := nodePos[id]; ok {
			return id
		}
		if label == "" {
			label = owner
		}
		addNode(GraphNode{ID: id, Type: "person", Label: label, Owner: owner})
		personIDs = append(personIDs, id)
		return id
	}
	// Layer 1: person hubs from the directory, one per distinct
	// owner, first directory entry for an owner wins the label.
	seenOwners := map[string]bool{}
	for _, p := range people {
		if p.Owner == "" || seenOwners[p.Owner] {
			continue
		}
		seenOwners[p.Owner] = true
		ensurePerson(p.Owner, p.Name)
	}
	ensurePerson(caller, caller)

	// ownsEdges links a source to its person hub, or to every
	// person hub when the source is shared.
	ownsEdges := func(srcID, effOwner string) {
		if effOwner == sharedOwnerTag {
			for _, pid := range personIDs {
				edges = append(edges, GraphEdge{From: pid, To: srcID, Kind: "owns"})
			}
			return
		}
		pid := ensurePerson(effOwner, effOwner)
		edges = append(edges, GraphEdge{From: pid, To: srcID, Kind: "owns"})
	}
	sourceID := func(effOwner, key string) string {
		return "source:" + effOwner + ":" + key
	}

	// Layer 2: the promoted skeleton, every contributor, counts
	// only. A group cut by the cap flags truncation; its chunks
	// can still not appear (chunk detail is search-only), so
	// nothing else is lost with it.
	for _, g := range groups {
		srcID := sourceID(g.Owner, g.Key)
		if _, ok := nodePos[srcID]; ok {
			continue
		}
		if len(nodes) >= limit {
			truncated = true
			break
		}
		addNode(GraphNode{ID: srcID, Type: "source", Label: g.Label, Owner: g.Owner, Count: g.Count})
		ownsEdges(srcID, g.Owner)
	}

	// Layer 3: chunk detail from the caller's owner-checked
	// search, under the caller's own sources and shared sources
	// only. Any other owner is skipped outright: searchCortexRaw
	// already filtered the raw payload, and this is the second
	// line of defense so no future search path can leak foreign
	// chunk detail into the map.
	sourceRank := map[string]int{}
	sourceTrust := map[string]string{}
	usedChunkIDs := map[string]bool{}
	includedIDs := map[string]int{} // chunk node id to chunk index, for related edges
	included := 0
	for i, ch := range chunks {
		effOwner := graphChunkEffectiveOwner(ch, caller)
		if effOwner != caller && effOwner != sharedOwnerTag {
			continue
		}
		srcID := sourceID(effOwner, graphSourceKey(ch))
		_, sourceKnown := nodePos[srcID]
		needed := 1
		if !sourceKnown {
			needed = 2
		}
		if len(nodes)+needed > limit {
			truncated = true
			break
		}
		if !sourceKnown {
			addNode(GraphNode{
				ID:    srcID,
				Type:  "source",
				Label: graphSourceLabel(ch, graphSourceKey(ch)),
				Owner: effOwner,
			})
			ownsEdges(srcID, effOwner)
		}
		trust := graphChunkTrust(ch)
		if rank := graphTrustRank(trust); sourceRank[srcID] == 0 || rank < sourceRank[srcID] {
			sourceRank[srcID] = rank
			sourceTrust[srcID] = trust
		}
		chunkID := graphChunkID(ch, i, usedChunkIDs)
		addNode(GraphNode{ID: chunkID, Type: "chunk", Label: graphChunkLabel(ch, i), Trust: trust, Owner: effOwner})
		edges = append(edges, GraphEdge{From: srcID, To: chunkID, Kind: "contains"})
		includedIDs[chunkID] = i
		included++
	}
	// Any graphable chunk left unvisited because the cap stopped
	// the walk also counts as truncation; skipped foreign chunks
	// are not truncation.
	if !truncated && included < countGraphableChunks(caller, chunks) {
		truncated = true
	}
	for id, trust := range sourceTrust {
		if pos, ok := nodePos[id]; ok {
			nodes[pos].Trust = trust
		}
	}

	// Related edges come only from link data present on the
	// chunks themselves, between chunks the graph actually
	// included. No data, no edges: links are never invented.
	seenRelated := map[string]bool{}
	for id, i := range includedIDs {
		for _, target := range graphChunkLinks(chunks[i]) {
			if target == id {
				continue
			}
			if _, ok := includedIDs[target]; !ok {
				continue
			}
			key := id + "\x00" + target
			if seenRelated[key] {
				continue
			}
			seenRelated[key] = true
			edges = append(edges, GraphEdge{From: id, To: target, Kind: "related"})
		}
	}
	return nodes, edges, included, truncated
}

// graphChunkEffectiveOwner resolves which contributor a search
// chunk belongs to for map placement: its own owner field, then
// its passport owner tag (ownerless chunks exist upstream and the
// client deliberately passes them through), then the caller.
func graphChunkEffectiveOwner(ch graphChunk, caller string) string {
	if o := strings.TrimSpace(ch.Owner); o != "" {
		return o
	}
	if o := strings.TrimSpace(ch.Passport.Tags.Owner); o != "" {
		return o
	}
	return caller
}

// graphChunkLinks returns the cross links a chunk declares, from
// either probe field, in order, blanks dropped.
func graphChunkLinks(ch graphChunk) []string {
	var out []string
	for _, list := range [][]string{ch.Related, ch.Links} {
		for _, id := range list {
			if id = strings.TrimSpace(id); id != "" {
				out = append(out, id)
			}
		}
	}
	return out
}

// countGraphableChunks counts the chunks buildGraph would include
// with an unlimited cap, so truncation reporting stays honest even
// when foreign chunks were skipped by the owner defense.
func countGraphableChunks(caller string, chunks []graphChunk) int {
	n := 0
	for _, ch := range chunks {
		effOwner := graphChunkEffectiveOwner(ch, caller)
		if effOwner != caller && effOwner != sharedOwnerTag {
			continue
		}
		n++
	}
	return n
}

// graphSourceKey flattens a chunk passport into its source
// identity, corpus plus path, exactly as cortexclient flattens it
// into Result.Source. A chunk with no passport falls back to its
// own source field, then to a single shared unknown bucket.
func graphSourceKey(ch graphChunk) string {
	key := ch.Passport.Corpus
	if ch.Passport.Path != "" {
		if key != "" {
			key += ":"
		}
		key += ch.Passport.Path
	}
	if key == "" {
		key = strings.TrimSpace(ch.Source)
	}
	if key == "" {
		key = "unknown"
	}
	return key
}

// graphSourceLabel prefers the document path for the map label,
// then the corpus, then the flattened key.
func graphSourceLabel(ch graphChunk, key string) string {
	if ch.Passport.Path != "" {
		return ch.Passport.Path
	}
	if ch.Passport.Corpus != "" {
		return ch.Passport.Corpus
	}
	return key
}

// graphChunkTrust resolves a chunk's trust state: the top-level
// trust field first, then the passport tag, then unverified. The
// default matters (PLAN S11): material with no stated trust is
// unverified, never dressed up as anything stronger.
func graphChunkTrust(ch graphChunk) string {
	if t := strings.TrimSpace(ch.Trust); t != "" {
		return t
	}
	if t := strings.TrimSpace(ch.Passport.Tags.Trust); t != "" {
		return t
	}
	return "unverified"
}

// graphTrustRank orders trust states for the source roll-up. The
// unverified family (unverified, ai_generated_unverified, and any
// value this build does not know) all rank lowest, so a source
// containing any of them can never roll up to a verified state.
func graphTrustRank(trust string) int {
	switch trust {
	case "proven_working":
		return 3
	case "verified_source":
		return 2
	default:
		return 1
	}
}

// graphChunkID picks a chunk node's id: the upstream chunk id,
// then its node id, then a positional id. Duplicates get a
// numeric suffix so two chunks can never collide into one node.
func graphChunkID(ch graphChunk, idx int, used map[string]bool) string {
	base := strings.TrimSpace(ch.ID)
	if base == "" {
		base = strings.TrimSpace(ch.NodeID)
	}
	if base == "" {
		base = fmt.Sprintf("chunk:%d", idx+1)
	}
	id := base
	for n := 2; used[id]; n++ {
		id = fmt.Sprintf("%s#%d", base, n)
	}
	used[id] = true
	return id
}

// graphChunkLabel labels a chunk node with its heading when it
// has one, else the first words of its text, else its id.
func graphChunkLabel(ch graphChunk, idx int) string {
	if h := strings.TrimSpace(ch.Heading); h != "" {
		return h
	}
	if words := strings.Fields(ch.Text); len(words) > 0 {
		if len(words) > 8 {
			words = words[:8]
		}
		return strings.Join(words, " ")
	}
	if strings.TrimSpace(ch.ID) != "" {
		return ch.ID
	}
	return fmt.Sprintf("chunk %d", idx+1)
}
