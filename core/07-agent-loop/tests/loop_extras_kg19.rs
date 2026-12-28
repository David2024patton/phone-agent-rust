//! KG19 loop extras proof: steering, side questions,
//! subagents, and goals driven end to end through the
//! real `AgentSession` command channel, the same JSON
//! the shell sends over JNI.

use pa_agent_loop::AgentSession;
use pa_config::Settings;
use serde_json::Value;

fn parse(json: &str) -> Value {
    serde_json::from_str(json).expect("action JSON parses")
}

fn begin() -> AgentSession {
    let begin_json = serde_json::json!({
        "mode": "act",
        "brain_class": "local",
        "window_tokens": 4096,
        "messages": [{ "role": "user", "content": "do the job" }],
        "tool_families": [],
        "plan_auto_approved": true,
    })
    .to_string();
    let (session, first) = AgentSession::begin(&begin_json, &Settings::default());
    assert_eq!(parse(&first)["action"], "call_model");
    session
}

fn cmd(session: &mut AgentSession, value: Value) -> Value {
    parse(&session.command(&value.to_string()))
}

#[test]
fn steering_drains_into_the_next_step_wrapped() {
    let mut session = begin();
    let queued = cmd(
        &mut session,
        serde_json::json!({"command":"steer","prompt_id":"p1","text":"turn left instead"}),
    );
    assert_eq!(queued["action"], "steering_queued");
    assert_eq!(queued["queued"], 1);
    // A plain text outcome ends the step; the next
    // call_model must carry the steering message wrapped.
    let outcome = serde_json::json!({
        "ok": true, "text": "working on it", "thought": false,
        "tool_calls": [], "finish_reason": "stop",
        "error_code": "", "error_message": "",
        "usage": {"prompt": 1, "completion": 1, "total": 2},
        "duration_ms": 1,
    });
    let next = parse(&session.report(&outcome.to_string()));
    if next["action"] == "call_model" {
        let messages = next["messages"].as_array().expect("messages");
        let steer = messages
            .iter()
            .find(|m| m["id"] == "steer-p1")
            .expect("steering message rides the next step");
        assert!(
            steer["content"]
                .as_str()
                .unwrap()
                .starts_with("<steering_message>"),
            "model copy is wrapped: {steer}"
        );
    } else {
        // The run finished with the text outcome; the
        // held message must still be takeable, never lost.
        let taken = cmd(&mut session, serde_json::json!({"command":"steer_take"}));
        assert_eq!(taken["messages"].as_array().unwrap().len(), 1);
    }
}

#[test]
fn side_question_builds_on_the_prefix_and_stays_out_of_the_chat() {
    let mut session = begin();
    let built = cmd(
        &mut session,
        serde_json::json!({"command":"side_question","text":"what is this doing?"}),
    );
    assert_eq!(built["action"], "side_question");
    let messages = built["messages"].as_array().unwrap();
    assert!(messages.last().unwrap()["content"]
        .as_str()
        .unwrap()
        .contains("<side_question>"));
    let recorded = cmd(
        &mut session,
        serde_json::json!({"command":"side_answer","text":"what is this doing?","note":"It is doing the job."}),
    );
    assert_eq!(recorded["action"], "side_recorded");
    // A second question replays the thread, and the main
    // prefix still opens the request.
    let again = cmd(
        &mut session,
        serde_json::json!({"command":"side_question","text":"and now?"}),
    );
    let messages = again["messages"].as_array().unwrap();
    assert!(messages.iter().any(|m| m["content"] == "do the job"));
    assert!(messages
        .iter()
        .any(|m| m["content"] == "It is doing the job."));
}

#[test]
fn subagent_lifecycle_through_commands() {
    let mut session = begin();
    let spawned = cmd(
        &mut session,
        serde_json::json!({"command":"subagent_spawn","id":"t1","note":"Scout","text":"find it","background":true}),
    );
    assert_eq!(spawned["action"], "run_subagent");
    assert_eq!(spawned["status"], "running");
    let nested = cmd(
        &mut session,
        serde_json::json!({"command":"subagent_spawn","id":"t2","note":"Nested","text":"x","depth":1}),
    );
    assert_eq!(nested["action"], "state");
    let finished = cmd(
        &mut session,
        serde_json::json!({"command":"subagent_report","id":"t1","allow":true,"text":"found it"}),
    );
    assert_eq!(finished["status"], "completed");
    let status = cmd(
        &mut session,
        serde_json::json!({"command":"subagent_status"}),
    );
    assert!(status["report"].as_str().unwrap().contains("found it"));
    let stop = cmd(
        &mut session,
        serde_json::json!({"command":"subagent_stop","id":"t1"}),
    );
    assert_eq!(stop["action"], "state");
}

#[test]
fn goal_judge_flow_continues_then_meets() {
    let mut session = begin();
    let set = cmd(
        &mut session,
        serde_json::json!({"command":"goal_set","text":"prove the extras"}),
    );
    assert_eq!(set["action"], "goal_set");
    assert!(set["kickoff"]
        .as_str()
        .unwrap()
        .starts_with("prove the extras"));
    let request = cmd(
        &mut session,
        serde_json::json!({"command":"goal_check_request"}),
    );
    assert_eq!(request["action"], "goal_check");
    assert!(request["judge_prompt"]
        .as_str()
        .unwrap()
        .contains("do not call tools"));
    let cont = cmd(
        &mut session,
        serde_json::json!({"command":"goal_check","text":"{\"verdict\":\"continue\",\"reason\":\"more proof\",\"next\":\"run checks\",\"changed\":\"built the surface\",\"parts\":[{\"name\":\"Surface\",\"done\":true}]}"}),
    );
    assert_eq!(cont["action"], "goal_continue");
    assert!(cont["message"]
        .as_str()
        .unwrap()
        .contains("Keep working toward the goal: prove the extras"));
    let met = cmd(
        &mut session,
        serde_json::json!({"command":"goal_check","text":"{\"verdict\":\"met\",\"reason\":\"proven\"}"}),
    );
    assert_eq!(met["action"], "goal_met");
    let status = cmd(&mut session, serde_json::json!({"command":"goal_status"}));
    assert!(status["text"].as_str().unwrap().contains("met"));
}
