package runexec

// Judge route resolution for the run core (modularity
// lane, Lane 8, Critic 8): the server route resolution that
// used to sit in the wiring shell, moved with the run core
// it serves. The route switch itself lives in judgedoors;
// this file is the run core's read of it.

import (
	"context"
	"errors"

	"criticworkbench/internal/judgedoors"
	"criticworkbench/internal/judgeroute"
	"criticworkbench/internal/provider"
)

// CurrentJudgeRoute reads the switch position in force.
func (e *Engine) CurrentJudgeRoute(ctx context.Context) judgeroute.Route {
	return judgedoors.Current(ctx)
}

// judgeRouteInputs assembles the resolution inputs from the
// server config. The legacy pair is the pre-switch
// MIMO_API_KEY / MIMO_BASE_URL, with the settings-store key
// already preferred over the env value, the same precedence
// buildPanelRunner has always applied; judgeroute documents
// the pair as the fallback a MiMo position with no key of its
// own resolves through.
func (e *Engine) JudgeRouteInputs(ctx context.Context) judgeroute.Inputs {
	legacyKey := e.cfg.MiMoAPIKey
	if stored, ok := e.h().MiMoKey(ctx); ok {
		legacyKey = stored
	}
	return judgedoors.Inputs(e.cfg, legacyKey)
}

// resolveServerRoute resolves the server route through the
// switch: the runProvider every "server" account rides, with
// the position's endpoint, key, and (for the local position)
// model filled in, and the position itself carried on the
// route so dispatch and the run stamp can name it. The local
// position forces sequential dispatch: the local judge serves
// one slot, so five critics at once would only queue on it,
// the same reasoning the local provider profile applies. The
// resolution emits one diag line naming the position and
// where its key came from, never a value.
func (e *Engine) resolveServerRoute(ctx context.Context) runProvider {
	// Corrupt setting (data integrity lane item 8, Critic 3,
	// 2026-12-06): the dispatch read goes through
	// CurrentChecked, and a corrupt saved record refuses the
	// run plainly instead of silently judging on the default
	// position. A store read failure keeps the lenient read:
	// the failure is already on the diag channel, and the
	// default position is the documented fallback for a store
	// that cannot be read at all.
	if judgedoors.Store() != nil {
		if _, _, err := judgedoors.CurrentChecked(ctx); err != nil && errors.Is(err, judgeroute.ErrCorruptSetting) {
			e.log.Refuse("provider", "judge_route_corrupt", "the judge route setting is corrupt; runs refuse until an admin sets the judge route again", "error", err.Error())
			return runProvider{name: provider.Server, refusal: "the judge route setting is corrupt: the saved switch position cannot be read, so no run can judge until an admin sets the judge route again"}
		}
	}
	position := judgedoors.Current(ctx)
	res := judgeroute.Resolve(position, e.JudgeRouteInputs(ctx))
	out := runProvider{
		name:       provider.Server,
		shape:      provider.ShapeOpenAI,
		endpoint:   res.Endpoint,
		apiKey:     res.APIKey,
		judgeRoute: position,
		keySource:  string(res.KeySource),
	}
	if position == judgeroute.Local {
		out.model = res.Model
		out.sequential = true
	}
	e.log.Info("provider", "judge_route_resolved", "server route resolved through the judge route switch", "route", string(position), "key_source", string(res.KeySource), "key_set", res.KeySet)
	return out
}
