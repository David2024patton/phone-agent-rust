package judgefit

import (
	"encoding/json"
	"fmt"
)

// optInt decodes a manifest number that may arrive as an
// integer, as a float with a zero fraction, or as null
// (the script's "not known" for a context it could not
// read). A missing or null value leaves Set false.
type optInt struct {
	Set   bool
	Value int64
}

func (o *optInt) UnmarshalJSON(b []byte) error {
	if string(b) == "null" {
		return nil
	}
	var i int64
	if err := json.Unmarshal(b, &i); err == nil {
		o.Set, o.Value = true, i
		return nil
	}
	var f float64
	if err := json.Unmarshal(b, &f); err == nil {
		o.Set, o.Value = true, int64(f)
		return nil
	}
	return fmt.Errorf("judgefit: manifest value %s is not a number", string(b))
}

// ptr returns the value as a pointer, or nil when unset,
// matching the stored record's optional-number shape.
func (o optInt) ptr() *int64 {
	if !o.Set {
		return nil
	}
	v := o.Value
	return &v
}

// value returns the number itself, or zero when unset.
func (o optInt) value() int64 {
	if !o.Set {
		return 0
	}
	return o.Value
}

// manifest is the parsed shape of the JSON judge_fit.py
// writes with --json-out. Only the fields the shelf keeps
// are decoded; the raw bytes are stored whole on the
// record, so nothing the script stamped is lost.
type manifest struct {
	Judge         string `json:"judge"`
	Kind          string `json:"kind"`
	ContextSource string `json:"context_source"`
	// Verdict is present only when the script measured
	// the judge and found it too small for slice audits
	// (the exit 1 shape): the script's own sentence saying
	// so, carried onto the shelf record verbatim.
	Verdict          string          `json:"verdict"`
	ModelMaxContext  optInt          `json:"model_max_context"`
	ServedContext    optInt          `json:"served_context"`
	EffectiveContext optInt          `json:"effective_context"`
	SliceBudget      optInt          `json:"slice_budget"`
	Details          manifestDetails `json:"details"`
}

// manifestDetails is the manifest's details object: the
// binding constraint's name, the server facts, the budget
// inputs the script actually used, and the GPU pool's
// memory figures where the machine reported them.
type manifestDetails struct {
	BindingLimit         string `json:"binding_limit"`
	Server               string `json:"server"`
	ServerURL            string `json:"server_url"`
	InstructionsTokens   optInt `json:"instructions_tokens"`
	OutputReserveTokens  optInt `json:"output_reserve_tokens"`
	GPUPoolVRAMBytes     optInt `json:"gpu_pool_vram_bytes"`
	GPUPoolFreeVRAMBytes optInt `json:"gpu_pool_free_vram_bytes"`
}

// parseManifest decodes one manifest the script wrote. A
// manifest with no judge name is refused: it cannot be
// shelved under an identity anyone could trust.
func parseManifest(raw []byte) (manifest, error) {
	var m manifest
	if err := json.Unmarshal(raw, &m); err != nil {
		return manifest{}, fmt.Errorf("judgefit: parsing the manifest judge_fit.py wrote: %w", err)
	}
	if m.Judge == "" {
		return manifest{}, fmt.Errorf("judgefit: the manifest judge_fit.py wrote names no judge")
	}
	return m, nil
}
