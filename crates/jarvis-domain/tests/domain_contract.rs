use jarvis_domain::{
    AgentCapabilities, AgentConnectionState, AgentId, AgentSessionId, AudioFrame, ConversationId,
    ConversationState, IdError, MessageId, PermissionRisk, PlaybackState, SessionId, SessionState,
    TaskState, TurnId, VoiceState,
};
use std::sync::Arc;

#[test]
fn agent_id_rejects_empty_long_and_invalid_characters() {
    assert!(matches!(AgentId::parse(""), Err(IdError::Empty("AgentId"))));
    assert!(AgentId::parse("opencode").is_ok());
    assert!(AgentId::parse("a".repeat(65)).is_err());
    assert!(matches!(
        AgentId::parse("OpenCode"),
        Err(IdError::InvalidCharacter { .. })
    ));
    assert!(AgentId::parse("open code").is_err());
    assert!(AgentId::parse("open/code").is_err());
}

#[test]
fn string_ids_validate_and_round_trip_through_json() {
    let agent_id = AgentId::parse("opencode").expect("valid agent id");
    let json = serde_json::to_string(&agent_id).unwrap();
    assert_eq!(json, "\"opencode\"");
    let decoded: AgentId = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, agent_id);

    assert!(serde_json::from_str::<AgentId>("\"\"").is_err());
    assert!(serde_json::from_str::<AgentId>("\"bad id\"").is_err());

    let session_ref = AgentSessionId::parse("ses_external_123").unwrap();
    assert_eq!(session_ref.as_str(), "ses_external_123");
    assert!(AgentSessionId::parse("").is_err());
    assert!(AgentSessionId::parse("a\nb").is_err());
    assert!(AgentSessionId::parse("a".repeat(257)).is_err());
}

#[test]
fn uuid_ids_are_distinct_types_with_unique_values() {
    let a = ConversationId::new();
    let b = ConversationId::new();
    assert_ne!(a, b);

    let parsed: ConversationId = a.to_string().parse().unwrap();
    assert_eq!(parsed, a);

    let json = serde_json::to_string(&a).unwrap();
    let decoded: ConversationId = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, a);

    let session: SessionId = SessionId::new();
    let message: MessageId = MessageId::new();
    let turn: TurnId = TurnId::new();
    assert_ne!(session.to_string(), message.to_string());
    assert_ne!(turn.to_string(), message.to_string());
}

#[test]
fn capabilities_default_to_none_and_round_trip() {
    let caps = AgentCapabilities::default();
    assert_eq!(caps, AgentCapabilities::none());
    assert!(!caps.streaming);
    assert!(!caps.permissions);
    assert!(!caps.session_resume);

    let json = serde_json::to_string(&caps).unwrap();
    let decoded: AgentCapabilities = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, caps);

    let only_streaming: AgentCapabilities = serde_json::from_str("{\"streaming\":true}").unwrap();
    assert!(only_streaming.streaming);
    assert!(!only_streaming.tool_events);
}

#[test]
fn session_state_uses_connection_state_contract() {
    let state: SessionState = AgentConnectionState::Ready;
    assert_eq!(state, AgentConnectionState::Ready);
    assert!(!state.is_terminal());
    assert!(AgentConnectionState::Closed.is_terminal());

    let json = serde_json::to_string(&state).unwrap();
    assert_eq!(json, "\"ready\"");
}

#[test]
fn conversation_state_machine_rejects_impossible_transitions() {
    use ConversationState::*;

    assert!(!Closed.can_transition_to(Closed));
    for next in [
        Idle,
        Listening,
        Transcribing,
        UserSpeaking,
        Submitting,
        AgentThinking,
        AgentStreaming,
        TtsPreparing,
        Speaking,
        Interrupted,
        WaitingForPermission,
        Completed,
        Error,
        Closed,
    ] {
        assert!(
            !ConversationState::Closed.can_transition_to(next),
            "Closed -> {next:?} yasak olmalı"
        );
    }

    assert!(!Interrupted.can_transition_to(Speaking));
    assert!(Interrupted.can_transition_to(Listening));
    assert!(!WaitingForPermission.can_transition_to(Speaking));
    assert!(WaitingForPermission.can_transition_to(AgentThinking));
    assert!(Idle.can_transition_to(Listening));
    assert!(Listening.can_transition_to(Transcribing));
    assert!(AgentStreaming.can_transition_to(TtsPreparing));
    assert!(TtsPreparing.can_transition_to(Speaking));
    assert!(Speaking.can_transition_to(Interrupted));
    assert!(Speaking.can_transition_to(Listening));

    let json = serde_json::to_string(&WaitingForPermission).unwrap();
    assert_eq!(json, "\"waiting_for_permission\"");
}

#[test]
fn task_voice_and_playback_states_serialize_stably() {
    assert!(TaskState::Completed.is_terminal());
    assert!(TaskState::Cancelled.is_terminal());
    assert!(!TaskState::Running.is_terminal());

    assert_eq!(
        serde_json::to_string(&VoiceState::SpeechDetected).unwrap(),
        "\"speech_detected\""
    );
    assert_eq!(
        serde_json::to_string(&PlaybackState::Playing).unwrap(),
        "\"playing\""
    );
}

#[test]
fn permission_risk_orders_from_read_only_to_destructive() {
    assert!(PermissionRisk::ReadOnly < PermissionRisk::LowRisk);
    assert!(PermissionRisk::HighRisk < PermissionRisk::Destructive);
    assert_eq!(
        serde_json::to_string(&PermissionRisk::Destructive).unwrap(),
        "\"destructive\""
    );
}

#[test]
fn audio_frame_validates_channel_and_sample_consistency() {
    let frame = AudioFrame {
        sample_rate_hz: 48_000,
        channels: 2,
        frames: 480,
        samples: Arc::from(vec![0.0_f32; 960]),
        captured_at: chrono::Utc::now(),
    };
    assert!(frame.is_well_formed());

    let malformed = AudioFrame {
        samples: Arc::from(vec![0.0_f32; 100]),
        ..frame
    };
    assert!(!malformed.is_well_formed());
}

#[test]
fn utc_timestamp_serializes_with_z_suffix() {
    let now = chrono::Utc::now();
    let json = serde_json::to_string(&now).unwrap();
    assert!(json.ends_with("Z\""), "UTC timestamp Z ile bitmeli: {json}");
    let _ = ConversationId::new();
}
