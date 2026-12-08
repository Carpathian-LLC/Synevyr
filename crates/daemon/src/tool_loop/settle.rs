//! Settling a round's calls, each in order: run at once, or first wait for a person's
//! decision when the call's grade needs one. Also where a model step picked back up after a
//! restart rebuilds its conversation.

use synevyr_protocol::methods::{CallStatus, ToolCallInfo};

use super::role::unknown;
use super::{Conversation, DECLINED, Halt, Host, Place, pass_on};
use crate::model_log::Recording;
use crate::providers::{CallTurn, ToolCall, ToolOutcome, Turn};
use crate::state::{StoredCall, StoredRound};
use crate::tools::Waiting;

impl<H: Host> Conversation<'_, H> {
    /// Settles round `round`'s `calls` in order and returns what goes back to the model.
    /// `waiting` is the gate place of the call that waited before a restart, and `recording`
    /// keeps up with the calls when the round has one.
    pub(super) async fn settle(
        &mut self,
        round: usize,
        mut calls: Vec<StoredCall>,
        mut waiting: Option<Waiting>,
        mut recording: Option<&mut Recording>,
    ) -> Result<Vec<ToolOutcome>, Halt> {
        for seq in 0..calls.len() {
            let Some(call) = calls.get_mut(seq) else {
                break;
            };
            let resumed =
                if call.info.status == CallStatus::Waiting { waiting.take() } else { None };
            let settled = self.settle_one(Place { round, seq }, call, resumed).await;
            if matches!(settled, Err(Halt::Interrupted)) {
                // Stopped as it ran or waited, it ends stopped for every caller: a chat tells
                // its client so, and a run's store marks it as the run ends. The log line says
                // the same.
                call.info.status = CallStatus::Stopped;
            }
            if let Some(recording) = recording.as_deref_mut() {
                recording.set_calls(calls.iter().map(|call| call.info.clone()).collect());
            }
            settled?;
        }
        Ok(calls.into_iter().map(outcome).collect())
    }

    /// Settles the call at `place`. `resumed` is its gate place when it waited before a
    /// restart.
    async fn settle_one(
        &mut self,
        place: Place,
        call: &mut StoredCall,
        resumed: Option<Waiting>,
    ) -> Result<(), Halt> {
        if finished(call.info.status) {
            return Ok(());
        }
        let Some(tool) = self.role.offered(&self.shared.tools, &call.called) else {
            let why = unknown(&call.called, &self.role.tools);
            return self.change(place, &mut call.info, CallStatus::Failed, Some(why)).await;
        };
        let info = &mut call.info;
        let asks = info.status == CallStatus::Waiting
            || !self.role.preauthorized.runs_unasked(tool.name(), info.grade);
        if asks {
            if !self.approved(place, info, resumed).await? {
                return Ok(());
            }
        } else {
            self.change(place, info, CallStatus::Running, None).await?;
        }
        let ran = tokio::select! {
            biased;
            () = self.ask.cancel.cancelled() => return Err(Halt::Interrupted),
            ran = self.shared.tools.run(
                &self.shared.store, tool, &info.arguments, self.role.playbook(),
            ) => ran,
        };
        let (status, result) = match ran {
            Ok(output) => (CallStatus::Done, output),
            Err(why) => (CallStatus::Failed, why),
        };
        self.change(place, info, status, Some(result)).await
    }

    /// Puts the call at `place` in the gate, unless `resumed` already holds its place there,
    /// waits for a person's decision and records it. `true` when the call is approved.
    async fn approved(
        &mut self,
        place: Place,
        info: &mut ToolCallInfo,
        resumed: Option<Waiting>,
    ) -> Result<bool, Halt> {
        let mut waiting = if let Some(waiting) = resumed {
            waiting
        } else {
            // In the gate before it's announced, so a decision sent on the announcement finds
            // it.
            let waiting = self.shared.gate.wait(&info.id, self.host.run());
            self.change(place, info, CallStatus::Waiting, None).await?;
            waiting
        };
        let decision = tokio::select! {
            // A daemon stop cancels the request that sent a decision at the same instant, so
            // that request never hears the call took, and a run must wait for it again at the
            // next start.
            biased;
            () = self.ask.cancel.cancelled() => return Err(self.stopped_waiting()),
            decision = waiting.decision() => decision,
        };
        let (approve, taken) = decision.map_or((false, None), |d| (d.approve, Some(d.taken)));
        if approve {
            self.change(place, info, CallStatus::Running, None).await?;
        } else {
            let declined = Some(DECLINED.to_owned());
            self.change(place, info, CallStatus::Declined, declined).await?;
        }
        if let Some(taken) = taken {
            // Whoever decided may have left already; the call goes on either way.
            let _ = taken.send(info.clone());
        }
        Ok(approve)
    }

    /// Why the answer stopped while a call waited. Only a run the daemon stopped picks the
    /// call back up at the next start, so only there it stays waiting; a chat, or a run a
    /// person cancelled, ends it.
    fn stopped_waiting(&self) -> Halt {
        if self.host.run().is_some() && self.shared.stopping.is_cancelled() {
            Halt::WhileWaiting
        } else {
            Halt::Interrupted
        }
    }

    /// Sets the call at `place` to `status` with `result`, and passes the change on.
    async fn change(
        &mut self,
        place: Place,
        info: &mut ToolCallInfo,
        status: CallStatus,
        result: Option<String>,
    ) -> Result<(), Halt> {
        info.status = status;
        info.result = result;
        self.host.changed(place, info).await?;
        Ok(())
    }

    /// Rebuilds the conversation from the `rounds` a model step recorded before a restart,
    /// each with the content its provider needs back when the same model is asked now,
    /// settles the last round, whose call waits in the gate at `waiting`, and returns the
    /// round to ask next. The last round writes a model-log line as its calls settle.
    pub(super) async fn rebuild(
        &mut self,
        rounds: Vec<StoredRound>,
        waiting: Waiting,
    ) -> Result<usize, Halt> {
        let next = rounds.len();
        let mut waiting = Some(waiting);
        for (round, stored) in rounds.into_iter().enumerate() {
            let mut recording =
                (round.saturating_add(1) == next).then(|| self.resumed_recording(round, &stored));
            if !stored.text.is_empty() {
                pass_on(&mut *self.host, &mut self.written, &stored.text, true);
            }
            self.recount(&stored.calls);
            let asked = stored.calls.iter().map(|call| ToolCall {
                id: call.provider_id.clone(),
                name: call.called.clone(),
                arguments: call.info.arguments.clone(),
            });
            // What a provider sent goes back only to the model that sent it, never to another
            // the step moved to while its call waited.
            let sent_here =
                stored.provider == self.route.provider && stored.model == self.route.model;
            let echo = stored.echo.filter(|_| sent_here);
            let asked = CallTurn::with_echo(stored.text, asked.collect(), echo);
            let results = if let Some(recording) = recording.as_mut() {
                self.settle(round, stored.calls, waiting.take(), Some(recording)).await?
            } else {
                stored.calls.into_iter().map(outcome).collect()
            };
            self.turns.push(Turn::Calls(asked));
            self.turns.push(Turn::Results(results));
        }
        Ok(next)
    }

    /// Counts the `calls` that ran before a restart toward the playbook's limit on calls run
    /// without asking, so the limit holds for the whole answer. The record doesn't say which
    /// calls a person approved, so each one that ran counts, and the answer may ask sooner.
    fn recount(&mut self, calls: &[StoredCall]) {
        let ran = |call: &&StoredCall| {
            matches!(call.info.status, CallStatus::Done | CallStatus::Failed | CallStatus::Stopped)
        };
        for call in calls.iter().filter(ran) {
            if let Some(tool) = self.role.offered(&self.shared.tools, &call.called) {
                self.role.preauthorized.runs_unasked(tool.name(), call.info.grade);
            }
        }
    }

    /// The model-log line of round `round`, which `stored` holds as its model answered it
    /// before a restart.
    fn resumed_recording(&self, round: usize, stored: &StoredRound) -> Recording {
        let caller = self.ask.caller.clone();
        let recording = self.shared.model_log.begin(&stored.provider, &stored.model, caller, &[]);
        recording.in_round(round).resumed(&stored.text)
    }
}

/// Whether a call in `status` has settled, so its result already went back to the model.
pub(crate) const fn finished(status: CallStatus) -> bool {
    match status {
        CallStatus::Done | CallStatus::Failed | CallStatus::Declined | CallStatus::Stopped => true,
        CallStatus::Pending | CallStatus::Waiting | CallStatus::Running => false,
    }
}

/// What goes back to the model for a settled `call`: anything but a finished run is an error.
pub(super) fn outcome(call: StoredCall) -> ToolOutcome {
    let is_error = call.info.status != CallStatus::Done;
    let content = call.info.result.unwrap_or_default();
    ToolOutcome { call_id: call.provider_id, name: call.called, content, is_error }
}
