//! Placement: which jobs may offload to the user's own home
//! computer (HARNESS-PLAN Phase 14, step 4).
//!
//! This module is the ONE placement gate. The handoff rule
//! (Phase 14 step 2, release 0.36.118) consults it through
//! the [`PlacementGate`] seam before any work moves at a
//! tool-result boundary, and no other code in the tree makes
//! a placement decision. One engine per job.
//!
//! The decision reads ONLY request metadata: the data class
//! names the request carries, its estimated sizes, the Pro
//! identity in whose name the job runs, and the manual
//! choice the user made for the job. It never reads a
//! payload. That is structural, not a promise:
//! [`PlacementRequest`] has no payload field, no message
//! text, no file contents, and no tool input, so there is
//! nothing in this module's inputs a payload could hide in.
//! The tests pin the request's field shape by construction
//! (every test builds the full struct literally) and pin
//! that class matching is by name only.
//!
//! Rules, in the order they are judged (first refusal wins,
//! so the reason always names the strongest rule):
//!
//! 1. Never-offload: any carried class named in the
//!    `never_offload_classes` setting refuses the job, at
//!    every other setting, manual choice included. This is
//!    the Phase 1 never-offload list, enforced here.
//! 2. By hand, keep local: a manual ForceLocal choice
//!    refuses the job.
//! 3. Master switch: `offload_enabled` off refuses the job.
//!    The default is off. Offload is denied unless allowed.
//! 4. By Pro: a job with a Pro context offloads only when
//!    that Pro id is named in `offload_allowed_pro_ids`. A
//!    job with no Pro context falls back to the global
//!    posture: refused unless `offload_allow_no_pro_jobs`
//!    is on.
//! 5. Size ceiling: when `offload_max_estimated_bytes` is
//!    above 0, a job estimated larger refuses.
//! 6. By hand, send it: a manual AllowOffload choice from
//!    the user for this job passes the size floor (rules 1
//!    to 5 still bind it; by hand never beats the
//!    never-offload list).
//! 7. Size floor: a job counts as big enough when its
//!    estimated tokens reach `offload_min_estimated_tokens`
//!    OR its estimated bytes reach
//!    `offload_min_estimated_bytes`. Smaller jobs stay on
//!    the phone.
//!
//! Debugging from birth: [`decide`] returns its diag line
//! with the verdict (reason name, class names, sizes, and
//! counts only, never a payload, because it never saw one).
//! Telemetry from birth: the caller emits the
//! [`TELEMETRY_EVENT_DECIDED`] pulse on the run's pulse
//! channel (Beacon, https://pulse.itak.live/pulse) beside
//! that diag line, carrying the event name, the verdict and
//! reason names, the class names, and the sizes only.
//! Linting from birth: this module is clippy clean under
//! the workspace gate, like every module in the tree.
//!
//! Inert until consulted: nothing in the tree calls this
//! gate yet (the handoff rule lands in 0.36.118, behind
//! this release in landing order, and adopts this seam at
//! its pre-gate). Until a caller exists, this module
//! changes no existing behavior.

use pa_config::Settings;

/// The Beacon pulse event name for one placement decision
/// (verdict name, reason name, class names, and sizes ride
/// beside it, never a payload).
pub const TELEMETRY_EVENT_DECIDED: &str = "placement_decided";

/// The user's manual choice for one job, where the run
/// shape supports asking. `Auto` (the stored default in
/// every caller) means the rules decide alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManualChoice {
    /// No manual word: the rules decide.
    Auto,
    /// The user said keep this job on the phone.
    ForceLocal,
    /// The user said this job may offload. Passes the size
    /// floor only; never beats the never-offload list, the
    /// master switch, the Pro rule, or the size ceiling.
    AllowOffload,
}

impl ManualChoice {
    /// The stored word this choice reads from. Any other
    /// word reads as `Auto`: an unknown word never sends a
    /// job off the phone on its own.
    pub fn from_word(word: &str) -> ManualChoice {
        match word.trim().to_ascii_lowercase().as_str() {
            "local" | "force_local" => ManualChoice::ForceLocal,
            "offload" | "allow_offload" => ManualChoice::AllowOffload,
            _ => ManualChoice::Auto,
        }
    }

    /// The stable name diagnostics and pulses carry.
    pub fn name(&self) -> &'static str {
        match self {
            ManualChoice::Auto => "auto",
            ManualChoice::ForceLocal => "force_local",
            ManualChoice::AllowOffload => "allow_offload",
        }
    }
}

/// The metadata one placement decision is made from. This
/// struct is the whole input: class NAMES, estimated sizes,
/// the Pro id, and the manual choice. There is deliberately
/// no payload field of any kind, so the decision cannot
/// read message text, file contents, tool inputs, or any
/// other content, by construction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacementRequest {
    /// The Pro (Pal) id the job runs under, or `None` when
    /// the job has no Pro context. The id only, never the
    /// Pro's prompt, memory, or knowledge.
    pub pro_id: Option<String>,
    /// The data class names the request carries (for
    /// example "private", "memory_recall", "tool_result").
    /// Names only; the content those classes describe never
    /// enters this struct.
    pub classes: Vec<String>,
    /// Estimated size of the job's context, in tokens.
    pub estimated_tokens: u64,
    /// Estimated size of the job's request, in bytes.
    pub estimated_bytes: u64,
    /// The user's manual choice for this job.
    pub manual: ManualChoice,
}

/// Why a job was refused, as a stable name for diagnostics
/// and pulses. The names are the contract; the wording on
/// any surface may change, these may not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlacementReason {
    /// A carried class is on the never-offload list. The
    /// class name that matched rides along (a name, never
    /// content).
    NeverOffloadClass(String),
    /// The user said keep this job local.
    ManualLocal,
    /// The master `offload_enabled` switch is off.
    MasterOff,
    /// The job's Pro is not in `offload_allowed_pro_ids`.
    ProNotAllowed,
    /// The job has no Pro context and
    /// `offload_allow_no_pro_jobs` is off.
    NoProContext,
    /// The job is over the `offload_max_estimated_bytes`
    /// ceiling.
    TooLarge,
    /// The job is under both size floors and carries no
    /// manual AllowOffload choice.
    BelowSizeFloor,
    /// Every rule passed.
    Allowed,
}

impl PlacementReason {
    /// The stable name diagnostics and pulses carry.
    pub fn name(&self) -> &'static str {
        match self {
            PlacementReason::NeverOffloadClass(_) => "never_offload_class",
            PlacementReason::ManualLocal => "manual_local",
            PlacementReason::MasterOff => "master_off",
            PlacementReason::ProNotAllowed => "pro_not_allowed",
            PlacementReason::NoProContext => "no_pro_context",
            PlacementReason::TooLarge => "too_large",
            PlacementReason::BelowSizeFloor => "below_size_floor",
            PlacementReason::Allowed => "allowed",
        }
    }
}

/// One placement verdict: may this job offload, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacementDecision {
    /// True only when every rule passed.
    pub allowed: bool,
    /// The reason, allowed or refused.
    pub reason: PlacementReason,
    /// The diag line for this decision: reason name, class
    /// names, sizes, and the manual choice name only.
    pub diag_line: String,
}

/// The placement policy, read from the `offload_*` and
/// `never_offload_classes` settings in pa-config. Built by
/// the caller from settings and handed in, so the gate's
/// rules can be tested without a settings file (the
/// HarnessConfig habit from the server provider shape).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacementPolicy {
    /// The master switch (`offload_enabled`).
    pub enabled: bool,
    /// Pro ids allowed to offload
    /// (`offload_allowed_pro_ids`).
    pub allowed_pro_ids: Vec<String>,
    /// Whether a no-Pro job may offload
    /// (`offload_allow_no_pro_jobs`).
    pub allow_no_pro_jobs: bool,
    /// The never-offload class names
    /// (`never_offload_classes`).
    pub never_offload_classes: Vec<String>,
    /// Size floor in estimated tokens
    /// (`offload_min_estimated_tokens`).
    pub min_estimated_tokens: u64,
    /// Size floor in estimated bytes
    /// (`offload_min_estimated_bytes`).
    pub min_estimated_bytes: u64,
    /// Size ceiling in estimated bytes, 0 for none
    /// (`offload_max_estimated_bytes`).
    pub max_estimated_bytes: u64,
}

impl PlacementPolicy {
    /// Build the policy from the app settings, the one
    /// place the placement setting names are read.
    pub fn from_settings(s: &Settings) -> PlacementPolicy {
        PlacementPolicy {
            enabled: s.offload_enabled,
            allowed_pro_ids: s.offload_allowed_pro_ids.clone(),
            allow_no_pro_jobs: s.offload_allow_no_pro_jobs,
            never_offload_classes: s.never_offload_classes.clone(),
            min_estimated_tokens: s.offload_min_estimated_tokens,
            min_estimated_bytes: s.offload_min_estimated_bytes,
            max_estimated_bytes: s.offload_max_estimated_bytes,
        }
    }

    /// The settings default posture, for tests and for any
    /// caller that has no settings file yet: master off, no
    /// Pro allowed, no-Pro jobs denied, the "private" class
    /// never offloads, the shipped size floors, no ceiling.
    /// Deny unless allowed, in data.
    pub fn conservative_default() -> PlacementPolicy {
        PlacementPolicy::from_settings(&Settings::default())
    }
}

/// The seam the handoff rule (0.36.118) consults: one
/// method, metadata in, verdict out. The handoff lane
/// recorded that it needs a settings seam this release
/// supplies; this trait is that seam, defined here so its
/// pre-gate adopts exactly this shape. Any second
/// implementation would be a second placement engine,
/// which the house rule forbids: adapters wrap THIS gate,
/// they do not re-decide.
pub trait PlacementGate {
    /// Decide one job's placement from its metadata only.
    fn decide(&self, req: &PlacementRequest) -> PlacementDecision;
}

/// The placement gate itself: a policy plus the pure
/// decision function. Stateless; one instance can serve
/// every handoff check in a run.
#[derive(Debug, Clone)]
pub struct PolicyGate {
    policy: PlacementPolicy,
}

impl PolicyGate {
    pub fn new(policy: PlacementPolicy) -> PolicyGate {
        PolicyGate { policy }
    }

    /// The policy this gate enforces.
    pub fn policy(&self) -> &PlacementPolicy {
        &self.policy
    }
}

impl PlacementGate for PolicyGate {
    fn decide(&self, req: &PlacementRequest) -> PlacementDecision {
        decide(&self.policy, req)
    }
}

fn class_matches(carried: &str, listed: &str) -> bool {
    carried.trim().eq_ignore_ascii_case(listed.trim())
}

fn refuse(
    policy: &PlacementPolicy,
    req: &PlacementRequest,
    reason: PlacementReason,
) -> PlacementDecision {
    build(policy, req, false, reason)
}

fn build(
    _policy: &PlacementPolicy,
    req: &PlacementRequest,
    allowed: bool,
    reason: PlacementReason,
) -> PlacementDecision {
    // The diag line carries names, sizes, and counts only.
    // It is built from the same metadata the decision read,
    // so it cannot leak a payload the gate never saw.
    let matched = match &reason {
        PlacementReason::NeverOffloadClass(name) => format!(" matched_class={name}"),
        _ => String::new(),
    };
    let diag_line = format!(
        "placement decided allowed={} reason={} manual={} classes={} tokens={} bytes={}{}",
        allowed,
        reason.name(),
        req.manual.name(),
        req.classes.len(),
        req.estimated_tokens,
        req.estimated_bytes,
        matched,
    );
    PlacementDecision {
        allowed,
        reason,
        diag_line,
    }
}

/// The one placement decision function. Pure: same policy
/// and same metadata, same verdict, no I/O, no payload.
pub fn decide(policy: &PlacementPolicy, req: &PlacementRequest) -> PlacementDecision {
    // Rule 1: the never-offload list binds first, over
    // every other setting and over the manual choice.
    for carried in &req.classes {
        if let Some(listed) = policy
            .never_offload_classes
            .iter()
            .find(|listed| class_matches(carried, listed))
        {
            return refuse(
                policy,
                req,
                PlacementReason::NeverOffloadClass(listed.trim().to_owned()),
            );
        }
    }
    // Rule 2: by hand, keep local.
    if req.manual == ManualChoice::ForceLocal {
        return refuse(policy, req, PlacementReason::ManualLocal);
    }
    // Rule 3: the master switch.
    if !policy.enabled {
        return refuse(policy, req, PlacementReason::MasterOff);
    }
    // Rule 4: by Pro, with the no-Pro fallback to the
    // global posture.
    match &req.pro_id {
        Some(pro_id) => {
            let named = policy
                .allowed_pro_ids
                .iter()
                .any(|id| id.trim() == pro_id.trim());
            if !named {
                return refuse(policy, req, PlacementReason::ProNotAllowed);
            }
        }
        None => {
            if !policy.allow_no_pro_jobs {
                return refuse(policy, req, PlacementReason::NoProContext);
            }
        }
    }
    // Rule 5: the size ceiling, when one is set.
    if policy.max_estimated_bytes > 0 && req.estimated_bytes > policy.max_estimated_bytes {
        return refuse(policy, req, PlacementReason::TooLarge);
    }
    // Rule 6: by hand, send it. The manual choice passes
    // the size floor only.
    if req.manual == ManualChoice::AllowOffload {
        return build(policy, req, true, PlacementReason::Allowed);
    }
    // Rule 7: the size floor, either measure reaching its
    // floor is enough.
    if req.estimated_tokens >= policy.min_estimated_tokens
        || req.estimated_bytes >= policy.min_estimated_bytes
    {
        return build(policy, req, true, PlacementReason::Allowed);
    }
    refuse(policy, req, PlacementReason::BelowSizeFloor)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_policy() -> PlacementPolicy {
        PlacementPolicy {
            enabled: true,
            allowed_pro_ids: vec!["pro-a".to_owned()],
            allow_no_pro_jobs: false,
            never_offload_classes: vec!["private".to_owned(), "memory_recall".to_owned()],
            min_estimated_tokens: 4096,
            min_estimated_bytes: 65_536,
            max_estimated_bytes: 0,
        }
    }

    fn big_job() -> PlacementRequest {
        PlacementRequest {
            pro_id: Some("pro-a".to_owned()),
            classes: vec!["tool_result".to_owned()],
            estimated_tokens: 8192,
            estimated_bytes: 32_768,
            manual: ManualChoice::Auto,
        }
    }

    #[test]
    fn default_posture_denies_everything() {
        let policy = PlacementPolicy::conservative_default();
        let d = decide(&policy, &big_job());
        assert!(!d.allowed);
        assert_eq!(d.reason.name(), "master_off");
    }

    #[test]
    fn never_offload_beats_master_pro_size_and_manual() {
        let policy = open_policy();
        let mut req = big_job();
        req.classes.push("Private".to_owned());
        req.manual = ManualChoice::AllowOffload;
        let d = decide(&policy, &req);
        assert!(!d.allowed);
        assert_eq!(
            d.reason,
            PlacementReason::NeverOffloadClass("private".to_owned())
        );
    }

    #[test]
    fn never_offload_matches_class_names_only_case_insensitive() {
        let policy = open_policy();
        let mut req = big_job();
        req.classes = vec!["MEMORY_RECALL".to_owned()];
        let d = decide(&policy, &req);
        assert!(!d.allowed);
        assert_eq!(d.reason.name(), "never_offload_class");
        // A class merely containing a listed name is a
        // different class and does not match.
        req.classes = vec!["not_private_notes".to_owned()];
        assert!(decide(&policy, &req).allowed);
    }

    #[test]
    fn manual_local_beats_an_otherwise_allowed_job() {
        let policy = open_policy();
        let mut req = big_job();
        req.manual = ManualChoice::ForceLocal;
        let d = decide(&policy, &req);
        assert!(!d.allowed);
        assert_eq!(d.reason, PlacementReason::ManualLocal);
    }

    #[test]
    fn pro_not_on_the_list_is_refused() {
        let policy = open_policy();
        let mut req = big_job();
        req.pro_id = Some("pro-b".to_owned());
        let d = decide(&policy, &req);
        assert!(!d.allowed);
        assert_eq!(d.reason, PlacementReason::ProNotAllowed);
    }

    #[test]
    fn no_pro_context_falls_back_to_the_global_posture() {
        let mut policy = open_policy();
        let mut req = big_job();
        req.pro_id = None;
        let d = decide(&policy, &req);
        assert!(!d.allowed);
        assert_eq!(d.reason, PlacementReason::NoProContext);
        policy.allow_no_pro_jobs = true;
        assert!(decide(&policy, &req).allowed);
    }

    #[test]
    fn size_floor_either_measure_qualifies() {
        let policy = open_policy();
        let mut req = big_job();
        req.estimated_tokens = 100;
        req.estimated_bytes = 100;
        let d = decide(&policy, &req);
        assert!(!d.allowed);
        assert_eq!(d.reason, PlacementReason::BelowSizeFloor);
        req.estimated_bytes = 65_536;
        assert!(decide(&policy, &req).allowed);
        req.estimated_bytes = 100;
        req.estimated_tokens = 4096;
        assert!(decide(&policy, &req).allowed);
    }

    #[test]
    fn manual_allow_passes_the_floor_but_not_the_ceiling() {
        let mut policy = open_policy();
        let mut req = big_job();
        req.estimated_tokens = 10;
        req.estimated_bytes = 10;
        req.manual = ManualChoice::AllowOffload;
        assert!(decide(&policy, &req).allowed);
        policy.max_estimated_bytes = 5;
        let d = decide(&policy, &req);
        assert!(!d.allowed);
        assert_eq!(d.reason, PlacementReason::TooLarge);
    }

    #[test]
    fn ceiling_zero_means_no_ceiling() {
        let policy = open_policy();
        let mut req = big_job();
        req.estimated_bytes = u64::MAX / 2;
        assert!(decide(&policy, &req).allowed);
    }

    #[test]
    fn gate_trait_and_free_function_agree() {
        let gate = PolicyGate::new(open_policy());
        let req = big_job();
        assert_eq!(gate.decide(&req), decide(gate.policy(), &req));
    }

    #[test]
    fn manual_word_parsing_never_defaults_to_offload() {
        assert_eq!(ManualChoice::from_word("local"), ManualChoice::ForceLocal);
        assert_eq!(
            ManualChoice::from_word("offload"),
            ManualChoice::AllowOffload
        );
        assert_eq!(ManualChoice::from_word("surprise"), ManualChoice::Auto);
        assert_eq!(ManualChoice::from_word(""), ManualChoice::Auto);
    }

    #[test]
    fn diag_line_carries_names_and_sizes_only() {
        let policy = open_policy();
        let d = decide(&policy, &big_job());
        assert!(d.diag_line.contains("reason=allowed"));
        assert!(d.diag_line.contains("tokens=8192"));
        assert!(d.diag_line.contains("classes=1"));
        // The telemetry event name is a stable constant.
        assert_eq!(TELEMETRY_EVENT_DECIDED, "placement_decided");
    }

    #[test]
    fn policy_reads_the_settings_surface() {
        let mut s = Settings::default();
        s.offload_enabled = true;
        s.offload_allowed_pro_ids = vec!["pro-a".to_owned()];
        let policy = PlacementPolicy::from_settings(&s);
        assert!(policy.enabled);
        assert_eq!(policy.allowed_pro_ids, vec!["pro-a".to_owned()]);
        assert_eq!(policy.never_offload_classes, vec!["private".to_owned()]);
        assert_eq!(policy.min_estimated_tokens, s.offload_min_estimated_tokens);
    }
}
