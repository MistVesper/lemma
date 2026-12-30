#![deny(clippy::wildcard_enum_match_arm)]

use crate::activity::Activity;
use crate::dock_view::{DockView, FailedTurn};
use crate::failure_action;
use crate::input_rejection::InputRejection;
use crate::model_choice::ModelChoice;
use crate::step_detail::DetailPatch;
use crate::step_view::StepState;
use crate::surface_output::SurfaceOutput;
use crate::surface_status::{RunView, SurfaceStatus};
use crate::touched::{DetailReach, Touched};
use crate::turn_view::{ReplyView, TurnState};

use super::SessionSurface;

impl SessionSurface {
    /// Collects what changed since the last output; `touched` bounds what is compared.
    pub(super) fn output(
        &mut self,
        touched: Touched,
        rejected: Option<InputRejection>,
    ) -> SurfaceOutput {
        let turns = if touched.turns {
            let open = self.is_turn_open();
            self.turns.update(&self.transcript, open)
        } else {
            None
        };
        SurfaceOutput {
            turns,
            status: self.status(),
            detail: self.detail_patch(touched.detail),
            rejected,
            effects: self.outbox.take_effects(),
        }
    }

    fn is_turn_open(&self) -> bool {
        match &self.activity {
            Activity::Idle => false,
            Activity::Sending { .. } => true,
            Activity::Running(run) => run.turn_open,
        }
    }

    fn detail_patch(&mut self, reach: DetailReach) -> Option<DetailPatch> {
        let inspection = self.inspection.as_mut()?;
        let is_reached = match reach {
            DetailReach::None => false,
            DetailReach::Live => self.transcript.tail.streams_step(&inspection.step_id),
            DetailReach::Any => true,
        };
        if is_reached {
            inspection.patch(&self.transcript)
        } else {
            None
        }
    }

    fn status(&self) -> SurfaceStatus {
        SurfaceStatus {
            phase: self.lifecycle.phase(),
            control: self.control,
            edit: self.edit_availability(),
            run: self.run_view(),
            dock: self.dock_view(),
            path_count: self.transcript.tree.path_count(),
            tree_revision: self.transcript.tree.revision(),
            last_model: self.transcript.last_model(),
            context_tokens: self.transcript.context_tokens(),
            total_usage: self.transcript.tree.total_usage(),
        }
    }

    fn run_view(&self) -> Option<RunView> {
        let (queued_count, reconnecting) = match &self.activity {
            Activity::Idle => return None,
            Activity::Sending { .. } => (self.held.len(), false),
            Activity::Running(run) => (run.queued_count, run.failures > 0),
        };
        let turn = self
            .turns
            .last()
            .filter(|turn| turn.state == TurnState::Open);
        let mut running_steps = turn
            .iter()
            .flat_map(|turn| &turn.steps)
            .filter(|step| step.state == StepState::Running)
            .peekable();
        let is_step_running = running_steps.peek().is_some();
        let running_tool = running_steps.find_map(|step| step.label.tool_name());
        Some(RunView {
            started_at: turn.map(|turn| turn.asked_at),
            running_tool: running_tool.map(str::to_owned),
            replying: turn.is_some() && !is_step_running && self.turns.last_ends_with_text(),
            queued_count: i32::try_from(queued_count).unwrap_or(i32::MAX),
            reconnecting,
        })
    }

    fn dock_view(&self) -> Option<DockView> {
        if self.lifecycle.is_rewinding() {
            return Some(DockView::Rewinding);
        }
        if !self.is_active()
            || !self.lifecycle.is_ready()
            || !matches!(self.activity, Activity::Idle)
        {
            return None;
        }
        let turn = self.turns.last()?;
        let TurnState::Failed(failure) = &turn.state else {
            return None;
        };
        Some(DockView::TurnFailed(FailedTurn {
            question_id: turn.question_id.clone(),
            failure: failure.clone(),
            actions: failure_action::failure_actions(failure),
            model: turn.reply.as_ref().and_then(reply_model),
        }))
    }
}

fn reply_model(reply: &ReplyView) -> Option<ModelChoice> {
    Some(ModelChoice {
        endpoint_id: reply.endpoint_id.clone()?,
        model: reply.model.clone()?,
    })
}
