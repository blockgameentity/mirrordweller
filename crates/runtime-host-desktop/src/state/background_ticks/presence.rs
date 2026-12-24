use serde_json::Value;
use vrcx_0_application_core::BackgroundCapabilitySessionIdentity;
use vrcx_0_application_game::{
    run_background_presence_automation, BackgroundPresenceAutomationState, BackgroundPresenceFacts,
};

use super::{
    background_capability_session_matches, emit_background_error, emit_background_info,
    BackgroundTickContext, BACKGROUND_PRESENCE_AUTOMATION_JOB, BACKGROUND_PRESENCE_CADENCE_SECONDS,
};

pub(in crate::state) async fn run_background_presence_tick(
    context: &BackgroundTickContext<'_>,
    presence_state: &mut BackgroundPresenceAutomationState,
    shared_facts: Option<(
        &BackgroundCapabilitySessionIdentity,
        &Result<BackgroundPresenceFacts, String>,
    )>,
) {
    context.background_jobs.mark_running(
        BACKGROUND_PRESENCE_AUTOMATION_JOB,
        "Running background presence automation.",
    );
    let Some((session_identity, facts_result)) = shared_facts else {
        context.background_jobs.mark_scheduled(
            BACKGROUND_PRESENCE_AUTOMATION_JOB,
            "Background presence automation is waiting for an authenticated session.",
            BACKGROUND_PRESENCE_CADENCE_SECONDS,
        );
        return;
    };
    let facts = match facts_result {
        Ok(facts) => facts,
        Err(error) => {
            tracing::warn!(error = %error, "background presence facts build failed");
            emit_background_error(
                context.event_bus,
                context.backend_runtime,
                format!("presence automation facts failed: {error}."),
            );
            context
                .background_jobs
                .mark_failed(BACKGROUND_PRESENCE_AUTOMATION_JOB, error.clone());
            return;
        }
    };
    let background_remote = crate::background_remote::DesktopBackgroundRemoteApi::new(
        std::sync::Arc::clone(context.web),
        std::sync::Arc::clone(context.world_cache),
    );
    let refresh_expectation = context
        .realtime_runtime
        .capture_current_user_refresh_expectation();
    let result = match run_background_presence_automation(
        context.config_store.as_ref(),
        &background_remote,
        context.auth_scope,
        context.remote_mutations.as_ref(),
        facts,
        presence_state,
    )
    .await
    {
        Ok(result) => result,
        Err(error) => {
            tracing::warn!(error = %error, "background presence automation failed");
            emit_background_error(
                context.event_bus,
                context.backend_runtime,
                format!("presence automation failed: {error}."),
            );
            context
                .background_jobs
                .mark_failed(BACKGROUND_PRESENCE_AUTOMATION_JOB, error.to_string());
            return;
        }
    };
    if let Some(updated_user) = result.updated_user.clone() {
        let accepted = refresh_expectation.is_some_and(|expectation| {
            context
                .realtime_runtime
                .apply_current_user_refreshed_snapshot_if_sequence(
                    expectation,
                    updated_user.into_value(),
                    result.patch.clone().into_value(),
                )
        });
        if !background_capability_session_matches(context.session_slot, &session_identity) {
            tracing::warn!("ignored stale background presence automation user update");
        } else if !accepted {
            tracing::warn!("ignored background presence automation update rejected by realtime");
        }
    }
    if result.applied {
        tracing::info!(
            patch = %result.patch.as_value(),
            rules = ?result.matched_rule_ids,
            "background presence automation applied"
        );
        emit_background_info(
            context.event_bus,
            context.backend_runtime,
            background_presence_applied_detail(&result.patch, result.matched_rule_ids.len()),
        );
    }
    context.background_jobs.mark_completed(
        BACKGROUND_PRESENCE_AUTOMATION_JOB,
        format!("Background presence automation tick: {}.", result.reason),
    );
    context.background_jobs.mark_scheduled(
        BACKGROUND_PRESENCE_AUTOMATION_JOB,
        "Next background presence automation tick is waiting.",
        BACKGROUND_PRESENCE_CADENCE_SECONDS,
    );
}

fn background_presence_applied_detail(patch: &Value, matched_rule_count: usize) -> String {
    let fields = patch
        .as_object()
        .map(|object| {
            let mut fields = object.keys().cloned().collect::<Vec<_>>();
            fields.sort();
            fields.join(", ")
        })
        .filter(|fields| !fields.is_empty())
        .unwrap_or_else(|| "none".into());
    format!("presence automation applied: fields {fields}; matched rules {matched_rule_count}.")
}
